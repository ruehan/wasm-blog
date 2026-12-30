//! Event-driven Wasm processes. Guests receive no WASI, JS, or shared memory.
#[path = "../apps/abi.rs"]
pub mod abi;
use crate::wm::{
    FILES, GALLERY, GARAGE, MONITOR, MUSIC, N, PREFS, PROFILE, PROJECTS, READER, STUDIO, TERM,
    TIMELINE,
};
use crate::{
    diagnostics::{Journal, Kind},
    wm::app_names,
};
use abi::*;
use std::collections::VecDeque;
use wasmi::{Caller, Config, Engine, Instance, Linker, Module, Store, TypedFunc};

const FILES_IMAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/files.wasm"));
const READER_IMAGE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/reader.wasm"));
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=performance, js_name=now)]
    pub(super) fn now_ms() -> f64;
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn now_ms() -> f64 {
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    ORIGIN
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.
}

const QUANTUM: u64 = 20000;

#[derive(Debug, PartialEq)]
pub enum Effect {
    Studio(i32, i32),
    StudioCommand(i32),
    Garage(i32, i32),
    Timeline(usize),
    Open(usize),
    Resource(usize, usize),
    Bookmark(usize),
    Scroll(usize, f32),
    View(Option<usize>, bool),
    Page(usize),
    Command(i32),
    Control(usize),
    Restart(usize),
    Configure(i32),
    Profile(usize),
    Project(Option<usize>),
    Mix(Option<usize>),
    Gallery(Option<usize>, Option<usize>),
}
struct Context {
    role: usize,
    files: usize,
    directories: usize,
    effects: Vec<Effect>,
    message: Option<i32>,
}
fn syscall(mut caller: Caller<'_, Context>, number: i32, a: i32, b: i32) -> i32 {
    let cx = caller.data_mut();
    let valid = (a as usize) < cx.files;
    let effect = match (cx.role, number) {
        (GALLERY, VIEW) if a >= -1 && b >= -1 => {
            Effect::Gallery(usize::try_from(a).ok(), usize::try_from(b).ok())
        }
        (MUSIC, VIEW) if a >= -1 => Effect::Mix(usize::try_from(a).ok()),
        (PROFILE, VIEW) if (0..PROFILE_TABS).contains(&a) => Effect::Profile(a as usize),
        (TIMELINE, VIEW) if (0..5).contains(&a) => Effect::Timeline(a as usize),
        (GARAGE, VIEW) if a >= -1 && b >= -1 => Effect::Garage(a, b),
        (PROJECTS, VIEW) if a >= -1 => Effect::Project(usize::try_from(a).ok()),
        (STUDIO, VIEW) if (0..3).contains(&a) && (0..3).contains(&b) => Effect::Studio(a, b),
        (STUDIO, COMMAND) if (1..=2).contains(&a) => Effect::StudioCommand(a),
        (TERM, COMMAND) => Effect::Command(a),
        (MONITOR, CONTROL) if (0..N as i32).contains(&a) => Effect::Control(a as usize),
        (MONITOR, RESTART) if (0..N as i32).contains(&a) => Effect::Restart(a as usize),
        (PREFS, CONFIGURE) if (0..4).contains(&a) => Effect::Configure(a),
        (_, COUNT) => return cx.files as i32,
        (FILES | TERM, SEND) if a == OPEN && (b as usize) < cx.files => {
            cx.message = Some(b);
            return 0;
        }
        (FILES, VIEW) if a == -1 || (a as usize) < cx.directories => {
            Effect::View(usize::try_from(a).ok(), b != 0)
        }
        (FILES, PAGE_NO) if a >= 0 => Effect::Page(a as usize),
        (READER, READ) if valid => Effect::Open(a as usize),
        (READER, MARK) if valid => Effect::Bookmark(a as usize),
        (READER, POSITION) if valid && f32::from_bits(b as u32).is_finite() => {
            Effect::Scroll(a as usize, f32::from_bits(b as u32))
        }
        _ => return -1,
    };
    if cx.effects.len() >= 8 {
        return -1;
    }
    cx.effects.push(effect);
    0
}

struct Process {
    pid: u64,
    started: f64,
    store: Store<Context>,
    instance: Instance,
    entry: TypedFunc<(i32, i32), ()>,
    events: u64,
}
pub struct Kernel {
    pub journal: Journal,
    engine: Engine,
    modules: [Module; N],
    processes: [Option<Process>; N],
    next: u64,
    pub events: u64,
    files: usize,
    volume_len: usize,
    dirs: usize,
    queue: VecDeque<(usize, i32, i32)>,
    pub failed: [bool; N],
}
impl Kernel {
    pub fn new(files: usize, dirs: usize) -> Self {
        let journal = Journal::boot();
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let modules = [
            FILES_IMAGE,
            READER_IMAGE,
            include_bytes!(concat!(env!("OUT_DIR"), "/terminal.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/monitor.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/settings.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/gallery.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/music.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/profile.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/projects.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/timeline.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/studio.wasm")),
            include_bytes!(concat!(env!("OUT_DIR"), "/garage.wasm")),
        ]
        .map(|bytes| Module::new(&engine, bytes).expect("invalid bundled executable"));
        Self {
            journal,
            engine,
            modules,
            processes: std::array::from_fn(|_| None),
            next: 1,
            events: 0,
            files,
            volume_len: files,
            dirs,
            queue: VecDeque::new(),
            failed: [false; N],
        }
    }
    pub fn set_volume_len(&mut self, len: usize) {
        assert!(len >= self.files);
        self.volume_len = len;
        for id in [FILES, TERM] {
            if let Some(p) = &mut self.processes[id] {
                p.store.data_mut().files = len;
            }
        }
    }
    pub fn stop(&mut self, id: usize) {
        if let Some(p) = self.processes[id].take() {
            self.journal.record(
                Kind::Process,
                tr_fmt!(
                    "{} 종료 · PID {}",
                    "{} stopped · PID {}",
                    app_names()[id],
                    p.pid
                ),
            );
        }
        self.queue.retain(|(target, _, _)| *target != id);
        self.failed[id] = false;
    }
    pub fn uptime(&self, id: usize, now: f64) -> Option<u64> {
        let start = self.processes[id].as_ref()?.started;
        Some(((now - start) / 1000.) as u64)
    }
    pub fn info(&self, id: usize) -> Option<(u64, usize, u64)> {
        let p = self.processes[id].as_ref()?;
        let bytes = p
            .instance
            .get_memory(&p.store, "memory")?
            .data_size(&p.store);
        Some((p.pid, bytes, p.events))
    }
    fn spawn(&mut self, id: usize) -> Result<(), wasmi::Error> {
        let mut store = Store::new(
            &self.engine,
            Context {
                role: id,
                files: if matches!(id, FILES | TERM) {
                    self.volume_len
                } else {
                    self.files
                },
                directories: self.dirs,
                effects: vec![],
                message: None,
            },
        );
        store.set_fuel(QUANTUM)?;
        let mut linker = Linker::new(&self.engine);
        linker.func_wrap("galpi", "syscall", syscall)?;
        let instance = linker
            .instantiate(&mut store, &self.modules[id])?
            .start(&mut store)?;
        let entry = instance.get_typed_func(&store, "event")?;
        let pid = self.next;
        self.next += 1;
        self.journal.record(
            Kind::Process,
            tr_fmt!(
                "{} 시작 · PID {pid}",
                "{} started · PID {pid}",
                app_names()[id]
            ),
        );
        self.processes[id] = Some(Process {
            pid,
            started: now_ms(),
            store,
            instance,
            entry,
            events: 0,
        });
        Ok(())
    }
    fn deliver(
        &mut self,
        id: usize,
        op: i32,
        arg: i32,
        out: &mut Vec<Effect>,
    ) -> Result<(), wasmi::Error> {
        if self.processes[id].is_none() {
            self.spawn(id)?;
        }
        let p = self.processes[id].as_mut().unwrap();
        p.store.set_fuel(QUANTUM)?;
        p.entry.call(&mut p.store, (op, arg))?;
        p.events += 1;
        self.events += 1;
        let cx = p.store.data_mut();
        // Commit effects only after normal return. A trap drops the whole process.
        for effect in &cx.effects {
            match effect {
                Effect::Control(app) | Effect::Restart(app) => self.journal.record(
                    Kind::Ipc,
                    format!(
                        "{} → {} · {}",
                        app_names()[id],
                        app_names()[*app],
                        if matches!(effect, Effect::Restart(_)) {
                            "RESTART"
                        } else {
                            "CONTROL"
                        }
                    ),
                ),
                Effect::Configure(_) => self.journal.record(
                    Kind::Kernel,
                    tr!("시스템 설정 적용", "Settings applied").into(),
                ),
                _ => {}
            }
        }
        out.append(&mut cx.effects);
        if let Some(doc) = cx.message.take() {
            if (doc as usize) < self.files {
                self.journal.ipc(id, READER, doc as usize);
                self.queue.push_back((READER, OPEN, doc));
            } else {
                out.push(Effect::Resource(id, doc as usize));
            }
        }
        Ok(())
    }
    pub fn send(&mut self, id: usize, op: i32, arg: i32) -> Vec<Effect> {
        let mut effects = vec![];
        self.queue.push_back((id, op, arg));
        while let Some((target, cmd, value)) = self.queue.pop_front() {
            if self.failed[target] {
                continue;
            }
            if self.deliver(target, cmd, value, &mut effects).is_err() {
                self.stop(target);
                self.failed[target] = true;
                self.journal.record(
                    Kind::Kernel,
                    tr_fmt!(
                        "{} · Wasm 실행 오류",
                        "{} · Wasm error",
                        app_names()[target]
                    ),
                );
            }
        }
        effects
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_services() {
        let mut k = Kernel::new(2, 1);
        for b in b"open" {
            k.send(TERM, INPUT, *b as i32);
        }
        assert_eq!(k.send(TERM, EXEC, 0), [Effect::Command(5)]);
        assert_eq!(k.send(TERM, OPEN, 1), [Effect::Open(1)]);
        assert_eq!(k.send(PREFS, CONFIGURE, 2), [Effect::Configure(2)]);
        assert_eq!(k.send(MONITOR, CONTROL, 0), [Effect::Control(0)]);
        assert!(k.send(TERM, CONTROL, 0).is_empty());
        assert!(k.send(MONITOR, CONTROL, N as i32).is_empty());
        assert!(k.send(TERM, RESTART, 0).is_empty());
        assert!(k.send(MONITOR, RESTART, -1).is_empty());
        assert_eq!(
            k.send(MONITOR, RESTART, TERM as i32),
            [Effect::Restart(TERM)]
        );
    }
    #[test]
    fn ipc_and_lifetime() {
        let mut k = Kernel::new(3, 2);
        assert_eq!(k.send(FILES, OPEN, 2), [Effect::Open(2)]);
        let pid = k.info(READER).unwrap().0;
        assert_ne!(pid, k.info(FILES).unwrap().0);
        assert_eq!(k.send(READER, CYCLE, 1), [Effect::Open(0)]);
        assert!(k.send(FILES, OPEN, -1).is_empty());
        assert_eq!(k.send(FILES, FILTER, 0)[0], Effect::View(None, true));
        k.stop(FILES);
        assert_eq!(k.info(FILES), None);
        assert_eq!(k.send(FILES, BROWSE, 0)[0], Effect::View(Some(0), false));
        assert_eq!(pid, k.info(READER).unwrap().0);
    }

    #[test]
    fn fault_is_local_and_restart_allocates_a_new_process() {
        let mut k = Kernel::new(2, 1);
        k.send(FILES, OPEN, 1);
        let pid = k.info(READER).unwrap().0;
        let saved = k.modules[READER].clone();
        k.stop(READER);
        // A valid, empty Wasm module cannot satisfy the app entry ABI.
        k.modules[READER] = Module::new(&k.engine, &b"\0asm\x01\0\0\0"[..]).unwrap();
        assert!(k.send(FILES, OPEN, 0).is_empty());
        assert_eq!(k.failed, std::array::from_fn(|i| i == READER));
        assert!(k.info(FILES).is_some());
        k.stop(READER);
        k.modules[READER] = saved;
        assert_eq!(k.send(FILES, OPEN, 0), [Effect::Open(0)]);
        assert!(k.info(READER).unwrap().0 > pid);
    }
    #[test]
    fn isolated_state_and_document_handles() {
        let mut k = Kernel::new(3, 2);
        k.send(READER, OPEN, 2);
        assert!(k.send(READER, OPEN, 3).is_empty());
        assert_eq!(k.send(READER, PIN, 0), [Effect::Bookmark(2)]);
        assert_eq!(
            k.send(READER, SCROLL, 32f32.to_bits() as i32),
            [Effect::Scroll(2, 32.)]
        );
        assert_eq!(
            k.send(FILES, PAGE, 1),
            [Effect::View(None, false), Effect::Page(1)]
        );
        assert_eq!(k.send(FILES, LIMIT, 0)[1], Effect::Page(0));
        assert!(Kernel::new(0, 1).send(READER, CYCLE, 1).is_empty());
    }
}
