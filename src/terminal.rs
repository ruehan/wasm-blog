use super::*;

#[derive(Default)]
pub struct Terminal {
    pub top: bool,
    pub line: String,
    pub lines: Vec<String>,
    history: Vec<String>,
    cursor: usize,
    arg: String,
    pub cwd: String,
    pub offset: f32,
    pub limit: f32,
}
impl Terminal {
    pub fn prompt(&self) -> String {
        format!("guest@galpi  /{}  $ ", self.cwd.trim_end_matches('/'))
    }
}
impl Desktop {
    pub(super) fn type_key(&mut self, key: &str) -> bool {
        let sh = &mut self.terminal;
        if sh.top && !matches!(key, "PageUp" | "PageDown") {
            if matches!(key, "q" | "Q" | "Escape") {
                self.diagnostic_action(diagnostics::Action::ExitTop);
            }
            return true;
        }
        match key {
            "Tab" => {
                let (start, part, paths) = if let Some((verb, arg)) = sh.line.split_once(' ') {
                    let base = arg.rfind('/').map_or(0, |i| i + 1);
                    let parent = content::resolve(&format!("{}.", sh.cwd), &arg[..base]);
                    let Some(dir) = parent.and_then(|p| self.vfs.folder(&p)) else {
                        return true;
                    };
                    let paths = self
                        .vfs
                        .children(dir)
                        .filter(|op| verb != "cd" || matches!(op, Op::Folder(_)))
                        .map(|op| self.vfs.name(op))
                        .collect::<Vec<_>>();
                    (verb.len() + 1 + base, &arg[base..], paths)
                } else {
                    (0, sh.line.as_str(), abi::COMMANDS.to_vec())
                };
                let matches = paths
                    .into_iter()
                    .filter(|s| s.starts_with(part))
                    .collect::<Vec<_>>();
                if let Some(&first) = matches.first() {
                    let mut common = first;
                    for s in &matches[1..] {
                        while !s.starts_with(common) {
                            common = &common[..common.char_indices().next_back().unwrap().0];
                        }
                    }
                    if common.len() > part.len() || matches.len() == 1 {
                        sh.line.replace_range(start.., common);
                        if start == 0 {
                            sh.line.push(' ');
                        }
                    } else {
                        sh.lines.push(matches.join("    "));
                        sh.lines.drain(..sh.lines.len().saturating_sub(500));
                        sh.offset = 0.;
                    }
                }
            }
            "Enter" => {
                let input = std::mem::take(&mut sh.line);
                sh.lines.push(format!("{}{input}", sh.prompt()));
                sh.history.push(input.clone());
                sh.cursor = sh.history.len();
                let mut parts = input.trim().splitn(2, char::is_whitespace);
                let verb = parts.next().unwrap_or("");
                sh.arg = parts.next().unwrap_or("").trim().to_owned();
                sh.offset = 0.;
                if !verb.is_empty() {
                    for b in verb.bytes().take(24) {
                        self.dispatch(TERM, abi::INPUT, b as i32);
                    }
                    self.dispatch(TERM, abi::EXEC, 0);
                }
            }
            "Backspace" => {
                sh.line.pop();
            }
            "ArrowUp" | "ArrowDown" => {
                sh.cursor = if key == "ArrowUp" {
                    sh.cursor.saturating_sub(1)
                } else {
                    (sh.cursor + 1).min(sh.history.len())
                };
                sh.line = sh.history.get(sh.cursor).cloned().unwrap_or_default();
            }
            "PageUp" | "PageDown" => {
                let dy = if key == "PageUp" { 150. } else { -150. };
                if scroll_offset(&mut sh.offset, dy, sh.limit) {
                    self.invalidate();
                }
                return true;
            }
            _ if key.chars().count() == 1 => {
                if sh.line.len() < 512 {
                    sh.line.push_str(key);
                }
            }
            _ => return false,
        }
        self.dirty = true;
        true
    }
    pub(super) fn command(&mut self, id: i32) {
        let sh = &mut self.terminal;
        let name = abi::COMMANDS.get(id as usize).copied().unwrap_or("");
        let path = content::resolve(&format!("{}.", sh.cwd), &sh.arg);
        let dir = path.as_deref().and_then(|p| self.vfs.folder(p));
        let file = path.as_deref().and_then(|p| self.vfs.find(p));
        let result = match name {
            "grep" => {
                let args = sh.arg.clone();
                if let Some((needle, path)) = args.split_once(char::is_whitespace) {
                    let file = content::resolve(&format!("{}.", sh.cwd), path.trim())
                        .and_then(|p| self.vfs.find(&p));
                    match file {
                        Some(i) => self
                            .file_text(i)
                            .lines()
                            .enumerate()
                            .filter(|(_, s)| s.contains(needle))
                            .take(450)
                            .map(|(i, s)| format!("{}: {s}", i + 1))
                            .collect::<Vec<_>>()
                            .join("\n"),
                        None => tr_fmt!(
                            "grep: 경로를 찾을 수 없습니다  {path}",
                            "grep: Path not found  {path}"
                        ),
                    }
                } else {
                    tr!("사용법  grep 검색어 파일", "Usage  grep pattern file").into()
                }
            }
            "uptime" => self.kernel.journal.uptime(),
            "neofetch" => self.neofetch(),
            "free" => self.memory_report(),
            "dmesg" => self.kernel.journal.dump(&sh.arg),
            "top" => {
                sh.top = true;
                return;
            }
            "tree" if dir.is_some() => self.tree(dir.unwrap()),
            "tree" if file.is_some() => sh.arg.clone(),
            "help" => abi::COMMANDS.join("   "),
            "pwd" => format!("/{}", sh.cwd.trim_end_matches('/')),
            "cd" if sh.arg.is_empty() => {
                sh.cwd.clear();
                return;
            }
            "cd" if dir.is_some() => {
                sh.cwd = self.vfs.folders[dir.unwrap()].clone();
                return;
            }
            "ls" if dir.is_some() => self
                .vfs
                .children(dir.unwrap())
                .map(|op| self.vfs.name(op))
                .collect::<Vec<_>>()
                .join("    "),
            "ls" if file.is_some() => sh.arg.clone(),
            "cat" if file.is_some() => self.file_text(file.unwrap()),
            "open" if file.is_some() => {
                self.dispatch(TERM, abi::OPEN, file.unwrap() as i32);
                return;
            }
            "open" if dir.is_some() => {
                let idx = dir.unwrap();
                self.launch(FILES);
                self.dispatch(FILES, abi::LIST, 0);
                self.dispatch(FILES, abi::FOLDER, idx as i32);
                return;
            }
            "tree" | "open" | "cat" | "ls" | "cd" => {
                tr_fmt!(
                    "{name}: 경로를 찾을 수 없습니다  {}",
                    "{name}: Path not found  {}",
                    sh.arg
                )
            }
            "ps" => (0..N)
                .filter_map(|i| {
                    self.kernel.info(i).map(|(pid, bytes, _)| {
                        format!("{pid}    {} KiB   {}", bytes / 1024, app_names()[i])
                    })
                })
                .collect::<Vec<_>>()
                .join("\n"),
            "clear" => {
                sh.lines.clear();
                return;
            }
            "exit" => {
                self.stop(TERM);
                return;
            }
            "uname" => "Galpi OS   wasm32".into(),
            "date" => format!("{}  {}", self.date, self.time),
            "echo" => sh.arg.clone(),
            _ => tr!(
                "알 수 없는 명령입니다. help로 명령어를 확인하세요.",
                "Unknown command. Type help to list commands."
            )
            .into(),
        };
        let sh = &mut self.terminal;
        sh.lines.extend(result.lines().map(str::to_string));
        sh.lines.drain(..sh.lines.len().saturating_sub(500));
    }

    fn tree(&self, dir: usize) -> String {
        let mut lines = vec![format!("/{}", self.vfs.folders[dir])];
        let mut stack = vec![(Op::Folder(dir), 0)];
        while let Some((op, depth)) = stack.pop() {
            if lines.len() >= 450 {
                lines.push(tr!("… 출력 생략", "… Output truncated").into());
                break;
            }
            if depth > 0 {
                lines.push(format!(
                    "{}+-- {}",
                    "    ".repeat((depth - 1).min(24)),
                    self.vfs.name(op)
                ));
            }
            if let Op::Folder(i) = op {
                let start = stack.len();
                stack.extend(self.vfs.children(i).map(|child| (child, depth + 1)));
                stack[start..].reverse();
            }
        }
        lines.join("\n")
    }
}
