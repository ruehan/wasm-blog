use super::*;

#[derive(Default)]
pub struct Terminal {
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
        match key {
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
                sh.offset =
                    (sh.offset + if key == "PageUp" { 150. } else { -150. }).clamp(0., sh.limit)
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
        let dir = path
            .as_ref()
            .and_then(|p| self.folders.iter().find(|f| f.trim_end_matches('/') == p));
        let file = self
            .posts
            .iter()
            .position(|p| Some(&p.path) == path.as_ref());
        let result = match name {
            "help" => abi::COMMANDS.join("   "),
            "pwd" => format!("/{}", sh.cwd.trim_end_matches('/')),
            "cd" if sh.arg.is_empty() => {
                sh.cwd.clear();
                return;
            }
            "cd" if dir.is_some() => {
                sh.cwd = dir.unwrap().clone();
                return;
            }
            "ls" if dir.is_some() => {
                let prefix = dir.unwrap().as_str();
                self.folders
                    .iter()
                    .chain(self.posts.iter().map(|p| &p.path))
                    .filter_map(|p| p.strip_prefix(prefix))
                    .filter(|s| !s.is_empty() && !s.trim_end_matches('/').contains('/'))
                    .collect::<Vec<_>>()
                    .join("    ")
            }
            "ls" if file.is_some() => sh.arg.clone(),
            "cat" if file.is_some() => self.posts[file.unwrap()].source.clone(),
            "open" if file.is_some() => {
                self.dispatch(TERM, abi::OPEN, file.unwrap() as i32);
                return;
            }
            "open" if dir.is_some() => {
                let idx = self.folders.iter().position(|p| Some(p) == dir).unwrap();
                self.launch(FILES);
                self.dispatch(FILES, abi::LIST, 0);
                self.dispatch(FILES, abi::FOLDER, idx as i32);
                return;
            }
            "open" | "cat" | "ls" | "cd" => format!("{name}: 경로를 찾을 수 없습니다  {}", sh.arg),
            "ps" => (0..N)
                .filter_map(|i| {
                    self.kernel.info(i).map(|(pid, bytes, _)| {
                        format!("{pid}    {} KiB   {}", bytes / 1024, APPS[i])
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
            _ => "알 수 없는 명령입니다. help로 명령어를 확인하세요.".into(),
        };
        sh.lines.extend(result.lines().map(str::to_string));
        sh.lines.drain(..sh.lines.len().saturating_sub(500));
    }
}
