use std::cmp::Reverse;
use std::collections::HashMap;
use std::io::Read;

use anyhow::{Context, Result};
use crossterm::event::KeyCode;
use md_tui::parser::parse_markdown;
use serde::Deserialize;

static EMBEDDED_DATA_JSON_ZST: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/embedded-data.json.zst"));
static EMBEDDED_COMMANDS_TAR_ZST: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/embedded-commands.tar.zst"));

#[derive(Debug, Clone, Deserialize)]
pub struct CommandDoc {
    pub n: String,
    pub p: String,
    pub d: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Search,
    Doc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPanel {
    List,
    Preview,
}

#[derive(Debug)]
pub struct AppState {
    pub items: Vec<CommandDoc>,
    pub query: String,
    pub filtered: Vec<usize>,
    pub selected: usize,
    pub mode: Mode,
    pub pending_g: bool,
    pub focus: FocusPanel,
    pub doc_title: String,
    pub doc_content: String,
    pub doc_scroll: u16,
    pub preview_title: String,
    pub preview_content: String,
    pub preview_scroll: u16,
    pub preview_hits: Vec<u16>,
    pub preview_hit_idx: usize,
    commands_cache: Option<HashMap<String, String>>,
    preview_loaded_p: String,
    pub preview_render_width: u16,
    pub doc_render_width: u16,
    pub should_quit: bool,
    pub status: String,
}

impl AppState {
    pub fn bootstrap() -> Result<Self> {
        let items = load_items()?;
        let mut app = Self::new(items);
        app.refresh_search();
        app.refresh_preview();
        Ok(app)
    }

    fn new(items: Vec<CommandDoc>) -> Self {
        Self {
            items,
            query: String::new(),
            filtered: Vec::new(),
            selected: 0,
            mode: Mode::Normal,
            pending_g: false,
            focus: FocusPanel::List,
            doc_title: String::new(),
            doc_content: String::new(),
            doc_scroll: 0,
            preview_title: String::new(),
            preview_content: String::new(),
            preview_scroll: 0,
            preview_hits: Vec::new(),
            preview_hit_idx: 0,
            commands_cache: None,
            preview_loaded_p: String::new(),
            preview_render_width: 80,
            doc_render_width: 100,
            should_quit: false,
            status:
                "h/l 切焦点, j/k 操作焦点面板, gg/G 首尾, / 搜索, n/N 跳匹配, Enter 全屏文档, q 退出"
                    .to_string(),
        }
    }

    pub fn refresh_search(&mut self) {
        self.filtered = fuzzy_search(&self.items, &self.query, 150);
        if self.selected >= self.filtered.len() {
            self.selected = self.filtered.len().saturating_sub(1);
        }
        self.refresh_preview();
    }

    fn selected_item(&self) -> Option<&CommandDoc> {
        self.filtered
            .get(self.selected)
            .and_then(|idx| self.items.get(*idx))
    }

    fn move_down(&mut self) {
        self.pending_g = false;
        match self.focus {
            FocusPanel::List => {
                if !self.filtered.is_empty() && self.selected + 1 < self.filtered.len() {
                    self.selected += 1;
                    self.refresh_preview();
                }
            }
            FocusPanel::Preview => {
                self.preview_scroll = self.preview_scroll.saturating_add(1);
            }
        }
    }

    fn move_up(&mut self) {
        self.pending_g = false;
        match self.focus {
            FocusPanel::List => {
                if self.selected > 0 {
                    self.selected -= 1;
                    self.refresh_preview();
                }
            }
            FocusPanel::Preview => {
                self.preview_scroll = self.preview_scroll.saturating_sub(1);
            }
        }
    }

    fn goto_first(&mut self) {
        self.pending_g = false;
        match self.mode {
            Mode::Doc => self.doc_scroll = 0,
            Mode::Normal | Mode::Search => match self.focus {
                FocusPanel::List => {
                    self.selected = 0;
                    self.refresh_preview();
                }
                FocusPanel::Preview => self.preview_scroll = 0,
            },
        }
    }

    fn goto_last(&mut self) {
        self.pending_g = false;
        match self.mode {
            Mode::Doc => self.doc_scroll = u16::MAX,
            Mode::Normal | Mode::Search => match self.focus {
                FocusPanel::List => {
                    if !self.filtered.is_empty() {
                        self.selected = self.filtered.len() - 1;
                        self.refresh_preview();
                    }
                }
                FocusPanel::Preview => self.preview_scroll = u16::MAX,
            },
        }
    }

    pub fn refresh_preview(&mut self) {
        let Some(item) = self.selected_item().cloned() else {
            self.preview_title = "预览".to_string();
            self.preview_content.clear();
            self.preview_loaded_p.clear();
            self.preview_scroll = 0;
            self.preview_hits.clear();
            self.preview_hit_idx = 0;
            return;
        };
        self.preview_title = format!("预览: {} ({})", item.n, item.p);
        if item.p == self.preview_loaded_p && !self.preview_content.is_empty() {
            self.preview_scroll = 0;
            self.rebuild_preview_hits();
            return;
        }
        self.preview_content = self
            .load_md_content(&item.p)
            .unwrap_or_else(|| format!("读取内嵌文档失败: {}", item.p));
        self.preview_loaded_p = item.p;
        self.preview_scroll = 0;
        self.rebuild_preview_hits();
    }

    fn rebuild_preview_hits(&mut self) {
        self.preview_hits.clear();
        self.preview_hit_idx = 0;
        let q = self.query.trim();
        if q.is_empty() || self.preview_content.is_empty() {
            return;
        }
        let mut root = parse_markdown(
            Some(self.preview_title.as_str()),
            &self.preview_content,
            self.preview_render_width.saturating_sub(2),
        );
        root.find_and_mark(q);
        self.preview_hits = root
            .search_results_heights()
            .into_iter()
            .map(|h| h as u16)
            .collect();
    }

    fn jump_preview_hit_next(&mut self) {
        if self.preview_hits.is_empty() {
            self.status = "当前预览无匹配高亮".to_string();
            return;
        }
        self.preview_hit_idx = (self.preview_hit_idx + 1) % self.preview_hits.len();
        self.preview_scroll = self.preview_hits[self.preview_hit_idx];
    }

    fn jump_preview_hit_prev(&mut self) {
        if self.preview_hits.is_empty() {
            self.status = "当前预览无匹配高亮".to_string();
            return;
        }
        if self.preview_hit_idx == 0 {
            self.preview_hit_idx = self.preview_hits.len() - 1;
        } else {
            self.preview_hit_idx -= 1;
        }
        self.preview_scroll = self.preview_hits[self.preview_hit_idx];
    }

    fn open_selected_doc(&mut self) {
        self.pending_g = false;
        let Some(item) = self.selected_item().cloned() else {
            self.status = "没有可打开的项目".to_string();
            return;
        };
        if let Some(content) = self.load_md_content(&item.p) {
            self.doc_title = format!("{} - {}", item.n, item.p);
            self.doc_content = content;
            self.doc_scroll = 0;
            self.mode = Mode::Doc;
            self.status = "文档模式: j/k 滚动, gg/G 首尾, n/N 跳匹配, q/Esc 返回".to_string();
        } else {
            self.status = format!("读取内嵌文档失败: {}", item.p);
        }
    }

    pub fn on_key(&mut self, code: KeyCode) {
        match self.mode {
            Mode::Normal => self.on_key_normal(code),
            Mode::Search => self.on_key_search(code),
            Mode::Doc => self.on_key_doc(code),
        }
    }

    fn on_key_normal(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('h') | KeyCode::Left => {
                self.pending_g = false;
                self.focus = FocusPanel::List;
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.pending_g = false;
                self.focus = FocusPanel::Preview;
            }
            KeyCode::Char('j') | KeyCode::Down => self.move_down(),
            KeyCode::Char('k') | KeyCode::Up => self.move_up(),
            KeyCode::Char('n') => self.jump_preview_hit_next(),
            KeyCode::Char('N') => self.jump_preview_hit_prev(),
            KeyCode::Char('G') => self.goto_last(),
            KeyCode::Char('g') => {
                if self.pending_g {
                    self.goto_first();
                } else {
                    self.pending_g = true;
                }
            }
            KeyCode::Char('/') => {
                self.pending_g = false;
                self.mode = Mode::Search;
                self.status = "搜索模式: 输入关键字, Enter 确认, Esc 返回".to_string();
            }
            KeyCode::Enter => self.open_selected_doc(),
            _ => self.pending_g = false,
        }
    }

    fn on_key_search(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status = "已退出搜索".to_string();
            }
            KeyCode::Enter => {
                self.refresh_search();
                self.mode = Mode::Normal;
                self.status = format!("共匹配 {} 条", self.filtered.len());
            }
            KeyCode::Backspace => {
                self.query.pop();
                self.refresh_search();
            }
            KeyCode::Char(c) => {
                self.query.push(c);
                self.refresh_search();
                if !self.preview_hits.is_empty() {
                    self.preview_scroll = self.preview_hits[0];
                    self.preview_hit_idx = 0;
                }
            }
            _ => {}
        }
    }

    fn on_key_doc(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.pending_g = false;
                self.status = "已返回列表".to_string();
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.pending_g = false;
                self.doc_scroll = self.doc_scroll.saturating_add(1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.pending_g = false;
                self.doc_scroll = self.doc_scroll.saturating_sub(1);
            }
            KeyCode::Char('G') => {
                self.pending_g = false;
                self.doc_scroll = u16::MAX;
            }
            KeyCode::Char('n') => self.jump_doc_hit_next(),
            KeyCode::Char('N') => self.jump_doc_hit_prev(),
            KeyCode::Char('g') => {
                if self.pending_g {
                    self.doc_scroll = 0;
                    self.pending_g = false;
                } else {
                    self.pending_g = true;
                }
            }
            _ => self.pending_g = false,
        }
    }

    fn jump_doc_hit_next(&mut self) {
        let q = self.query.trim();
        if q.is_empty() {
            self.status = "搜索词为空，无法跳转".to_string();
            return;
        }
        let mut root = parse_markdown(
            Some(self.doc_title.as_str()),
            &self.doc_content,
            self.doc_render_width.saturating_sub(2),
        );
        root.find_and_mark(q);
        let hits: Vec<u16> = root
            .search_results_heights()
            .into_iter()
            .map(|h| h as u16)
            .collect();
        if hits.is_empty() {
            self.status = "当前文档无匹配高亮".to_string();
            return;
        }
        let next = hits
            .iter()
            .copied()
            .find(|line| *line > self.doc_scroll)
            .unwrap_or(hits[0]);
        self.doc_scroll = next;
    }

    fn jump_doc_hit_prev(&mut self) {
        let q = self.query.trim();
        if q.is_empty() {
            self.status = "搜索词为空，无法跳转".to_string();
            return;
        }
        let mut root = parse_markdown(
            Some(self.doc_title.as_str()),
            &self.doc_content,
            self.doc_render_width.saturating_sub(2),
        );
        root.find_and_mark(q);
        let hits: Vec<u16> = root
            .search_results_heights()
            .into_iter()
            .map(|h| h as u16)
            .collect();
        if hits.is_empty() {
            self.status = "当前文档无匹配高亮".to_string();
            return;
        }
        let prev = hits
            .iter()
            .rev()
            .copied()
            .find(|line| *line < self.doc_scroll)
            .unwrap_or(*hits.last().unwrap_or(&0));
        self.doc_scroll = prev;
    }

    fn load_md_content(&mut self, p: &str) -> Option<String> {
        if self.commands_cache.is_none() {
            self.commands_cache = match load_commands_map() {
                Ok(map) => Some(map),
                Err(_) => Some(HashMap::new()),
            };
        }

        let trimmed = p.trim_matches('/');
        let rel = format!("{trimmed}.md");
        self.commands_cache
            .as_ref()?
            .get(&rel)
            .cloned()
    }
}

fn load_items() -> Result<Vec<CommandDoc>> {
    let mut decoder = zstd::stream::read::Decoder::new(EMBEDDED_DATA_JSON_ZST)
        .context("data.json zst 解压器创建失败")?;
    let mut json = String::new();
    decoder
        .read_to_string(&mut json)
        .context("data.json zst 解压为字符串失败")?;

    let commands: std::collections::BTreeMap<String, CommandDoc> =
        serde_json::from_str(&json).context("解析内嵌 data.json 失败")?;
    Ok(commands.into_values().collect())
}

fn fuzzy_search(items: &[CommandDoc], query: &str, limit: usize) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..items.len()).take(limit).collect();
    }
    let q = query.to_lowercase();
    let mut scored: Vec<(i32, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(idx, item)| {
            let name = item.n.to_lowercase();
            let desc = item.d.to_lowercase();

            let mut score = 0;
            if name.starts_with(&q) {
                score += 120;
            }
            if name.contains(&q) {
                score += 80;
            }
            if desc.contains(&q) {
                score += 50;
            }
            if is_subsequence(&name, &q) {
                score += 30;
            }
            if is_subsequence(&desc, &q) {
                score += 10;
            }
            if score == 0 {
                return None;
            }
            Some((score, idx))
        })
        .collect();

    scored.sort_by_key(|(score, idx)| (Reverse(*score), items[*idx].n.len()));
    scored.into_iter().take(limit).map(|(_, idx)| idx).collect()
}

fn is_subsequence(text: &str, pattern: &str) -> bool {
    if pattern.is_empty() {
        return true;
    }
    let mut it = pattern.chars();
    let mut current = it.next();
    for c in text.chars() {
        if Some(c) == current {
            current = it.next();
            if current.is_none() {
                return true;
            }
        }
    }
    false
}

fn load_commands_map() -> Result<HashMap<String, String>> {
    let decoder = zstd::stream::read::Decoder::new(EMBEDDED_COMMANDS_TAR_ZST)
        .context("commands.tar.zst 解压器创建失败")?;
    let mut archive = tar::Archive::new(decoder);

    let mut out = HashMap::new();
    for entry in archive.entries().context("读取 tar 入口失败")? {
        let mut entry = entry.context("解析 tar entry 失败")?;
        let path = entry
            .path()?
            .to_string_lossy()
            .to_string();

        // build.rs 中的 tar 名称是“相对 command/ 的路径”，这里基本可直接作为 key。
        // 仍保留一个健壮性处理，避免出现 `./foo.md` 或 `command/foo.md` 这类前缀。
        let key = path
            .strip_prefix("./")
            .or_else(|| path.strip_prefix("command/"))
            .unwrap_or(path.as_str());

        if !key.ends_with(".md") {
            continue;
        }

        let mut buf = String::new();
        entry
            .read_to_string(&mut buf)
            .with_context(|| format!("读取 tar 文件失败: {}", key))?;
        out.insert(key.to_string(), buf);
    }

    Ok(out)
}
