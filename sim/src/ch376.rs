//! Minimal CH376S UART emulator. Protocol matches `scripts/python/ch376_sim.py`.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

const SYNC1: u8 = 0x57;
const SYNC2: u8 = 0xAB;

const CMD_GET_IC_VER: u8 = 0x01;
const CMD_CHECK_EXIST: u8 = 0x06;
const CMD_GET_STATUS: u8 = 0x22;
const CMD_RD_USB_DATA0: u8 = 0x27;
const CMD_SET_USB_MODE: u8 = 0x15;
const CMD_DISK_CONNECT: u8 = 0x30;
const CMD_DISK_MOUNT: u8 = 0x31;
const CMD_SET_FILE_NAME: u8 = 0x2F;
const CMD_FILE_OPEN: u8 = 0x32;
const CMD_FILE_ENUM_GO: u8 = 0x33;
const CMD_FILE_CREATE: u8 = 0x34;
const CMD_FILE_ERASE: u8 = 0x35;
const CMD_FILE_CLOSE: u8 = 0x36;
const CMD_DIR_CREATE: u8 = 0x40;
const CMD_BYTE_READ: u8 = 0x3A;
const CMD_BYTE_RD_GO: u8 = 0x3B;
const CMD_BYTE_WRITE: u8 = 0x3C;
const CMD_BYTE_WR_GO: u8 = 0x3D;
const CMD_WR_REQ_DATA: u8 = 0x2D;
const CMD_DIR_INFO_READ: u8 = 0x37;
const CMD_READ_VAR8: u8 = 0x0A;
const CMD_WRITE_VAR8: u8 = 0x0B;

const INT_SUCCESS: u8 = 0x14;
const INT_CONNECT: u8 = 0x15;
const INT_DISK_READ: u8 = 0x1D;
const INT_DISK_WRITE: u8 = 0x1E;
const CMD_RET_SUCCESS: u8 = 0x51;
const ERR_MISS_FILE: u8 = 0x42;
const ERR_OPEN_DIR: u8 = 0x41;

const VAR_FILE_DIR_INDEX: u8 = 0x3B;
const DIR_ATTR_DIRECTORY: u8 = 0x10;
const DIR_ATTR_LFN: u8 = 0x0F;
const LFN_LAST: u8 = 0x40;

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenMode {
    File,
    Dir,
    DirOpen,
}

pub struct Ch376 {
    root: PathBuf,
    rx: VecDeque<u8>,
    sync: u8,
    collect_path: bool,
    path_buf: Vec<u8>,
    pending_cmd: Option<u8>,
    param_lo: Option<u8>,
    mounted: bool,
    last_status: u8,
    set_name: String,
    cwd: PathBuf,
    aliases: HashMap<String, PathBuf>,
    lfn_by_short: HashMap<String, Vec<[u8; 32]>>,
    short_entry_by_short: HashMap<String, [u8; 32]>,
    open_mode: Option<OpenMode>,
    open_path: Option<PathBuf>,
    file_pos: usize,
    dir_entries: Vec<[u8; 32]>,
    dir_index: usize,
    dir_read_entries: Vec<[u8; 32]>,
    dir_read_index: usize,
    pending_payload: Option<Vec<u8>>,
    info_lfn: Vec<[u8; 32]>,
    info_short_entry: [u8; 32],
    info_dir_index: usize,
    write_expect: usize,
    write_buf: Vec<u8>,
    byte_write_len: usize,
    write_var_idx: Option<u8>,
}

impl Ch376 {
    pub fn open(root: &Path) -> Result<Self, String> {
        fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
        let root = root
            .canonicalize()
            .map_err(|e| format!("{}: {e}", root.display()))?;
        Ok(Self {
            cwd: root.clone(),
            root,
            rx: VecDeque::new(),
            sync: 0,
            collect_path: false,
            path_buf: Vec::new(),
            pending_cmd: None,
            param_lo: None,
            mounted: false,
            last_status: INT_SUCCESS,
            set_name: String::new(),
            aliases: HashMap::new(),
            lfn_by_short: HashMap::new(),
            short_entry_by_short: HashMap::new(),
            open_mode: None,
            open_path: None,
            file_pos: 0,
            dir_entries: Vec::new(),
            dir_index: 0,
            dir_read_entries: Vec::new(),
            dir_read_index: 0,
            pending_payload: None,
            info_lfn: Vec::new(),
            info_short_entry: [0; 32],
            info_dir_index: 0,
            write_expect: 0,
            write_buf: Vec::new(),
            byte_write_len: 0,
            write_var_idx: None,
        })
    }

    pub fn read_status(&self) -> u8 {
        let mut status = 0x02;
        if !self.rx.is_empty() {
            status |= 0x01;
        }
        status
    }

    pub fn read_data(&mut self) -> u8 {
        self.rx.pop_front().unwrap_or(0)
    }

    pub fn write_data(&mut self, value: u8) {
        if self.write_expect > 0 {
            self.write_buf.push(value);
            self.write_expect -= 1;
            if self.write_expect == 0 {
                self.finish_write_payload();
            }
            return;
        }
        if self.pending_cmd.is_some() {
            self.feed_param(value);
            return;
        }
        if self.collect_path {
            if value == 0 {
                self.collect_path = false;
                self.set_name = String::from_utf8_lossy(&self.path_buf).to_ascii_uppercase();
                self.path_buf.clear();
            } else {
                self.path_buf.push(value);
            }
            return;
        }
        if value == SYNC1 {
            self.sync = 1;
        } else if self.sync == 1 {
            self.sync = if value == SYNC2 { 2 } else { 0 };
        } else if self.sync == 2 {
            self.sync = 0;
            self.dispatch(value);
        }
    }

    fn enqueue(&mut self, bytes: &[u8]) {
        self.rx.extend(bytes.iter().copied());
    }

    fn respond_status(&mut self, code: u8) {
        self.last_status = code;
        self.enqueue(&[code]);
    }

    fn respond_int(&mut self, code: u8) {
        if code == INT_DISK_READ || code == INT_DISK_WRITE {
            self.respond_status(code);
        } else {
            self.last_status = code;
            self.enqueue(&[CMD_RET_SUCCESS, code]);
        }
    }

    fn queue_payload(&mut self, data: Vec<u8>) {
        self.pending_payload = Some(data);
        self.respond_status(INT_DISK_READ);
    }

    fn send_rd_usb_data0(&mut self) {
        let data = self.pending_payload.take().unwrap_or_default();
        self.rx.push_back(data.len() as u8);
        self.rx.extend(data);
    }

    fn resolve_path(&self, name: &str) -> PathBuf {
        let name = name.trim().to_ascii_uppercase();
        if name.is_empty() || name == "/" || name == "*" || name == "/*" {
            return self.root.clone();
        }
        if name == ".." || name == "/.." {
            if self.cwd != self.root {
                return self.cwd.parent().unwrap_or(&self.root).to_path_buf();
            }
            return self.root.clone();
        }
        let absolute = name.starts_with('/');
        let mut rel = if absolute {
            name.trim_start_matches('/').to_string()
        } else {
            name.clone()
        };
        if let Some(stripped) = rel.strip_suffix("/*") {
            rel = stripped.to_string();
        }
        let mut path = if absolute {
            self.root.clone()
        } else {
            self.cwd.clone()
        };
        for part in rel.replace('\\', "/").split('/') {
            if part.is_empty() || part == "." {
                continue;
            }
            if part == ".." {
                if path != self.root {
                    path = path.parent().unwrap_or(&self.root).to_path_buf();
                }
                continue;
            }
            let cand = path.join(part);
            if cand.exists() {
                path = cand;
            } else if let Some(alias) = self.aliases.get(part) {
                path = alias.clone();
            } else {
                path = cand;
            }
        }
        path
    }

    fn build_dir_listing(&mut self, directory: &Path, include_lfn: bool) -> Vec<[u8; 32]> {
        let mut entries = Vec::new();
        self.aliases.clear();
        self.lfn_by_short.clear();
        self.short_entry_by_short.clear();
        let mut items: Vec<PathBuf> = match fs::read_dir(directory) {
            Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
            Err(_) => return entries,
        };
        items.sort_by_key(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
        });
        let mut used = Vec::<String>::new();
        for item in items {
            let name = item
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.starts_with('.') {
                continue;
            }
            let mut short = short_83(&name);
            if used.iter().any(|u| u == &short) {
                let (base, ext) = split_short(&short);
                let mut n = 2;
                loop {
                    let cand = if ext.is_empty() {
                        format!("{}~{n}", &base[..base.len().min(6)])
                    } else {
                        format!("{}~{n}.{ext}", &base[..base.len().min(6)])
                    };
                    if !used.iter().any(|u| u == &cand) {
                        short = cand;
                        break;
                    }
                    n += 1;
                }
            }
            used.push(short.clone());
            let key = short.to_ascii_uppercase();
            self.aliases.insert(key.clone(), item.clone());
            let name11 = fat_name11(&short);
            let cksum = fat_checksum(&name11);
            let lfn = if is_strict_83(&name) {
                Vec::new()
            } else {
                lfn_entries(&name, cksum)
            };
            self.lfn_by_short.insert(key.clone(), lfn.clone());
            let entry = if item.is_dir() {
                fat_dir_entry(&short, 0, true)
            } else if item.is_file() {
                let size = item.metadata().map(|m| m.len() as u32).unwrap_or(0);
                fat_dir_entry(&short, size, false)
            } else {
                continue;
            };
            self.short_entry_by_short.insert(key, entry);
            if include_lfn {
                entries.extend(lfn);
            }
            entries.push(entry);
        }
        entries
    }

    fn open_directory_enum(&mut self, directory: PathBuf) {
        self.open_mode = Some(OpenMode::Dir);
        self.open_path = Some(directory.clone());
        self.dir_entries = self.build_dir_listing(&directory, false);
        self.dir_index = 0;
        if let Some(first) = self.dir_entries.first().copied() {
            self.dir_index = 1;
            self.queue_payload(first.to_vec());
        } else {
            self.respond_status(ERR_MISS_FILE);
        }
    }

    fn open_directory_only(&mut self, directory: PathBuf, short: &str) {
        self.open_mode = Some(OpenMode::DirOpen);
        self.open_path = Some(directory.clone());
        self.cwd = directory.clone();
        self.dir_read_entries = self.build_dir_listing(&directory, true);
        self.dir_read_index = 0;
        self.bind_dir_info(short);
        self.respond_status(ERR_OPEN_DIR);
    }

    fn open_root_for_read(&mut self) {
        self.open_mode = Some(OpenMode::DirOpen);
        self.open_path = Some(self.root.clone());
        self.cwd = self.root.clone();
        let root = self.root.clone();
        self.dir_read_entries = self.build_dir_listing(&root, true);
        self.dir_read_index = 0;
        self.respond_status(ERR_OPEN_DIR);
    }

    fn bind_dir_info(&mut self, short: &str) {
        let key = short.to_ascii_uppercase();
        self.info_lfn = self.lfn_by_short.get(&key).cloned().unwrap_or_default();
        self.info_short_entry = self
            .short_entry_by_short
            .get(&key)
            .copied()
            .unwrap_or_else(|| fat_dir_entry(short, 0, false));
        self.info_dir_index = self.info_lfn.len();
    }

    fn dir_info_read(&mut self, mut index: u8) {
        if index == 0xFF {
            index = self.info_dir_index as u8;
        }
        if index as usize == self.info_dir_index {
            self.queue_payload(self.info_short_entry.to_vec());
            return;
        }
        if (index as usize) < self.info_lfn.len() {
            self.queue_payload(self.info_lfn[index as usize].to_vec());
            return;
        }
        self.respond_status(ERR_MISS_FILE);
    }

    fn open_file(&mut self, path: PathBuf) {
        if !path.is_file() {
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        self.open_mode = Some(OpenMode::File);
        self.open_path = Some(path.clone());
        self.file_pos = 0;
        let mut short = self
            .aliases
            .iter()
            .find(|(_, p)| *p == &path)
            .map(|(k, _)| k.clone());
        if short.is_none() {
            let generated = short_83(&path.file_name().unwrap_or_default().to_string_lossy());
            let key = generated.to_ascii_uppercase();
            if !self.short_entry_by_short.contains_key(&key) {
                let size = path.metadata().map(|m| m.len() as u32).unwrap_or(0);
                self.aliases.insert(key.clone(), path.clone());
                self.short_entry_by_short
                    .insert(key.clone(), fat_dir_entry(&generated, size, false));
                let lfn = if is_strict_83(&path.file_name().unwrap_or_default().to_string_lossy()) {
                    Vec::new()
                } else {
                    lfn_entries(
                        &path.file_name().unwrap_or_default().to_string_lossy(),
                        fat_checksum(&fat_name11(&generated)),
                    )
                };
                self.lfn_by_short.insert(key.clone(), lfn);
            }
            short = Some(key);
        }
        self.bind_dir_info(short.as_deref().unwrap_or("FILE"));
        self.respond_int(INT_SUCCESS);
    }

    fn enum_next(&mut self) {
        if self.open_mode != Some(OpenMode::Dir) || self.dir_index >= self.dir_entries.len() {
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        let entry = self.dir_entries[self.dir_index];
        self.dir_index += 1;
        self.queue_payload(entry.to_vec());
    }

    fn read_file_chunk(&mut self, mut length: usize) {
        if self.open_mode == Some(OpenMode::DirOpen) {
            length = length.clamp(1, 0xFF);
            if self.dir_read_index >= self.dir_read_entries.len() {
                self.respond_int(INT_SUCCESS);
                return;
            }
            let entry = self.dir_read_entries[self.dir_read_index];
            self.dir_read_index += 1;
            let chunk = entry[..length.min(32)].to_vec();
            if chunk.is_empty() {
                self.respond_int(INT_SUCCESS);
            } else {
                self.queue_payload(chunk);
            }
            return;
        }
        if self.open_mode != Some(OpenMode::File) || self.open_path.is_none() {
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        length = if length == 0 { 0x100 } else { length.clamp(1, 0xFF) };
        let path = self.open_path.clone().unwrap();
        let data = match fs::read(&path) {
            Ok(data) => data,
            Err(_) => {
                self.respond_status(ERR_MISS_FILE);
                return;
            }
        };
        let end = (self.file_pos + length).min(data.len());
        let chunk = data[self.file_pos.min(data.len())..end].to_vec();
        self.file_pos += chunk.len();
        if chunk.is_empty() {
            self.respond_int(INT_SUCCESS);
        } else {
            self.queue_payload(chunk);
        }
    }

    fn finish_write_payload(&mut self) {
        let Some(path) = self.open_path.clone() else {
            return;
        };
        let data = std::mem::take(&mut self.write_buf);
        let mut existing = fs::read(&path).unwrap_or_default();
        let end = self.file_pos + data.len();
        if end > existing.len() {
            existing.resize(end, 0);
        }
        existing[self.file_pos..self.file_pos + data.len()].copy_from_slice(&data);
        if fs::write(&path, existing).is_err() {
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        self.file_pos += data.len();
        self.respond_int(INT_SUCCESS);
    }

    fn feed_param(&mut self, value: u8) {
        let Some(cmd) = self.pending_cmd else {
            return;
        };
        match cmd {
            CMD_CHECK_EXIST => {
                self.pending_cmd = None;
                self.enqueue(&[value ^ 0xFF]);
            }
            CMD_SET_USB_MODE => {
                self.pending_cmd = None;
                self.respond_status(INT_SUCCESS);
            }
            CMD_FILE_CLOSE => {
                self.pending_cmd = None;
                self.open_mode = None;
                self.open_path = None;
                self.respond_status(INT_SUCCESS);
            }
            CMD_DIR_INFO_READ => {
                self.pending_cmd = None;
                self.dir_info_read(value);
            }
            CMD_READ_VAR8 => {
                self.pending_cmd = None;
                let out = if value == VAR_FILE_DIR_INDEX {
                    self.info_dir_index as u8
                } else {
                    0
                };
                self.enqueue(&[out]);
            }
            CMD_WRITE_VAR8 => {
                if self.write_var_idx.is_none() {
                    self.write_var_idx = Some(value);
                    return;
                }
                self.pending_cmd = None;
                self.write_var_idx = None;
            }
            CMD_BYTE_READ | CMD_BYTE_WRITE => {
                if self.param_lo.is_none() {
                    self.param_lo = Some(value);
                    return;
                }
                let length = self.param_lo.unwrap() as usize | ((value as usize) << 8);
                self.pending_cmd = None;
                self.param_lo = None;
                if cmd == CMD_BYTE_READ {
                    self.read_file_chunk(if length == 0 { 0x100 } else { length });
                } else {
                    self.byte_write_len = if length == 0 { 0x100 } else { length };
                    self.write_buf.clear();
                    self.respond_int(INT_DISK_WRITE);
                }
            }
            _ => self.pending_cmd = None,
        }
    }

    fn dispatch(&mut self, cmd: u8) {
        match cmd {
            CMD_SET_FILE_NAME => {
                self.path_buf.clear();
                self.collect_path = true;
            }
            CMD_CHECK_EXIST | CMD_SET_USB_MODE | CMD_DIR_INFO_READ | CMD_READ_VAR8 => {
                self.pending_cmd = Some(cmd);
            }
            CMD_WRITE_VAR8 => {
                self.pending_cmd = Some(cmd);
                self.write_var_idx = None;
            }
            CMD_BYTE_READ | CMD_BYTE_WRITE | CMD_FILE_CLOSE => {
                self.pending_cmd = Some(cmd);
                self.param_lo = None;
            }
            CMD_RD_USB_DATA0 => self.send_rd_usb_data0(),
            CMD_GET_STATUS => self.respond_status(self.last_status),
            CMD_GET_IC_VER => self.enqueue(&[0x20]),
            CMD_DISK_CONNECT => {
                let code = if self.mounted {
                    INT_CONNECT
                } else {
                    INT_SUCCESS
                };
                self.respond_status(code);
            }
            CMD_DISK_MOUNT => {
                self.mounted = true;
                self.cwd = self.root.clone();
                self.respond_status(INT_SUCCESS);
            }
            CMD_FILE_OPEN => self.handle_file_open(),
            CMD_FILE_ENUM_GO => self.enum_next(),
            CMD_FILE_CREATE => self.handle_file_create(),
            CMD_FILE_ERASE => self.handle_file_erase(),
            CMD_DIR_CREATE => self.handle_dir_create(),
            CMD_BYTE_RD_GO | CMD_BYTE_WR_GO => self.respond_int(INT_SUCCESS),
            CMD_WR_REQ_DATA => {
                let want = if self.byte_write_len == 0 {
                    0x40
                } else {
                    self.byte_write_len
                };
                self.enqueue(&[want as u8]);
                self.write_expect = want;
            }
            _ => self.respond_status(INT_SUCCESS),
        }
    }

    fn handle_file_open(&mut self) {
        let name = self.set_name.clone();
        if name == "/" || name == "\\" {
            self.open_root_for_read();
            return;
        }
        if name == "/*" || name == "*" || name.ends_with("/*") {
            let dir = self.resolve_path(&name);
            self.open_directory_enum(dir);
            return;
        }
        let mut path = self.resolve_path(&name);
        let key = name.trim().trim_start_matches('/').to_ascii_uppercase();
        if !path.exists() {
            if let Some(alias) = self.aliases.get(&key) {
                path = alias.clone();
            }
        }
        if !path.exists() {
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        if path.is_dir() {
            let parent = path.parent().unwrap_or(&self.root).to_path_buf();
            let _ = self.build_dir_listing(&parent, false);
            let mut short = if self.aliases.contains_key(&key) {
                key.clone()
            } else {
                short_83(&path.file_name().unwrap_or_default().to_string_lossy())
            };
            if !self.aliases.contains_key(&short.to_ascii_uppercase()) {
                self.aliases
                    .insert(short.to_ascii_uppercase(), path.clone());
                self.short_entry_by_short.insert(
                    short.to_ascii_uppercase(),
                    fat_dir_entry(&short, 0, true),
                );
                let host = path.file_name().unwrap_or_default().to_string_lossy();
                if !is_strict_83(&host) {
                    self.lfn_by_short.insert(
                        short.to_ascii_uppercase(),
                        lfn_entries(&host, fat_checksum(&fat_name11(&short))),
                    );
                }
            }
            short = short.to_ascii_uppercase();
            self.open_directory_only(path, &short);
            return;
        }
        self.open_file(path);
    }

    fn handle_file_create(&mut self) {
        let path = self.resolve_path(&self.set_name);
        if path.is_dir() {
            self.respond_status(ERR_OPEN_DIR);
            return;
        }
        if let Some(parent) = path.parent() {
            if fs::create_dir_all(parent).is_err() {
                self.respond_status(ERR_MISS_FILE);
                return;
            }
        }
        if fs::write(&path, []).is_err() {
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        self.open_mode = Some(OpenMode::File);
        self.open_path = Some(path);
        self.file_pos = 0;
        self.write_buf.clear();
        self.respond_int(INT_SUCCESS);
    }

    fn handle_file_erase(&mut self) {
        let open_dir = matches!(self.open_mode, Some(OpenMode::DirOpen | OpenMode::Dir))
            && self.open_path.is_some();
        let mut path = if open_dir {
            self.open_path.clone()
        } else {
            Some(self.resolve_path(&self.set_name))
        };
        if let Some(p) = &path {
            if !p.exists() && !open_dir {
                let key = self
                    .set_name
                    .trim()
                    .trim_start_matches('/')
                    .to_ascii_uppercase();
                if let Some(alias) = self.aliases.get(&key) {
                    path = Some(alias.clone());
                }
            }
        }
        let Some(path) = path else {
            self.open_mode = None;
            self.open_path = None;
            self.respond_status(ERR_MISS_FILE);
            return;
        };
        if !path.exists() || path == self.root {
            self.open_mode = None;
            self.open_path = None;
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        if path.is_dir() && !open_dir {
            self.respond_status(ERR_OPEN_DIR);
            return;
        }
        let result = if path.is_dir() {
            let empty = fs::read_dir(&path)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false);
            if !empty {
                self.respond_status(ERR_MISS_FILE);
                return;
            }
            fs::remove_dir(&path)
        } else {
            fs::remove_file(&path)
        };
        if result.is_err() {
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        if path == self.cwd {
            self.cwd = path
                .parent()
                .filter(|p| *p != path)
                .unwrap_or(&self.root)
                .to_path_buf();
        }
        self.open_mode = None;
        self.open_path = None;
        self.respond_int(INT_SUCCESS);
    }

    fn handle_dir_create(&mut self) {
        let path = self.resolve_path(&self.set_name);
        if path.exists() {
            if path.is_dir() {
                self.open_mode = Some(OpenMode::DirOpen);
                self.open_path = Some(path.clone());
                self.cwd = path;
                self.respond_int(INT_SUCCESS);
                return;
            }
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        if fs::create_dir(&path).is_err() {
            self.respond_status(ERR_MISS_FILE);
            return;
        }
        self.open_mode = Some(OpenMode::DirOpen);
        self.open_path = Some(path.clone());
        self.cwd = path;
        self.respond_int(INT_SUCCESS);
    }
}

fn is_strict_83(name: &str) -> bool {
    if name != name.to_ascii_uppercase() || name.contains(' ') {
        return false;
    }
    if let Some((base, ext)) = name.split_once('.') {
        if ext.contains('.') {
            return false;
        }
        (1..=8).contains(&base.len())
            && ext.len() <= 3
            && base.chars().all(|c| c.is_ascii_alphanumeric())
            && (ext.is_empty() || ext.chars().all(|c| c.is_ascii_alphanumeric()))
    } else {
        (1..=8).contains(&name.len()) && name.chars().all(|c| c.is_ascii_alphanumeric())
    }
}

fn short_83(name: &str) -> String {
    if is_strict_83(name) {
        return name.to_ascii_uppercase();
    }
    let (base, ext) = name
        .rsplit_once('.')
        .map(|(b, e)| (b, e))
        .unwrap_or((name, ""));
    let cleaned: String = base
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let cleaned = if cleaned.is_empty() {
        "FILE".to_string()
    } else {
        cleaned
    };
    let ext3: String = ext
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .take(3)
        .collect();
    let short = format!("{}~1", &cleaned[..cleaned.len().min(6)]);
    if ext3.is_empty() {
        short
    } else {
        format!("{short}.{ext3}")
    }
}

fn split_short(short: &str) -> (String, String) {
    short
        .split_once('.')
        .map(|(b, e)| (b.to_string(), e.to_string()))
        .unwrap_or((short.to_string(), String::new()))
}

fn fat_name11(short_name: &str) -> [u8; 11] {
    let (base, ext) = split_short(short_name);
    let mut out = [b' '; 11];
    for (i, b) in base.bytes().take(8).enumerate() {
        out[i] = b;
    }
    for (i, b) in ext.bytes().take(3).enumerate() {
        out[8 + i] = b;
    }
    out
}

fn fat_checksum(name11: &[u8; 11]) -> u8 {
    let mut s = 0u8;
    for b in name11 {
        s = ((s >> 1) | if s & 1 != 0 { 0x80 } else { 0 }).wrapping_add(*b);
    }
    s
}

fn lfn_entries(long_name: &str, checksum: u8) -> Vec<[u8; 32]> {
    let mut chars: Vec<u16> = long_name.encode_utf16().collect();
    chars.push(0);
    while chars.len() % 13 != 0 {
        chars.push(0xFFFF);
    }
    let nslots = chars.len() / 13;
    let mut slots = Vec::new();
    for ord_i in (1..=nslots).rev() {
        let chunk = &chars[(ord_i - 1) * 13..ord_i * 13];
        let mut entry = [0u8; 32];
        let mut seq = ord_i as u8;
        if ord_i == nslots {
            seq |= LFN_LAST;
        }
        entry[0] = seq;
        entry[11] = DIR_ATTR_LFN;
        entry[13] = checksum;
        let offs = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30];
        for (i, code) in chunk.iter().enumerate() {
            entry[offs[i]] = (*code & 0xFF) as u8;
            entry[offs[i] + 1] = (*code >> 8) as u8;
        }
        slots.push(entry);
    }
    slots
}

fn fat_dir_entry(short_name: &str, size: u32, is_dir: bool) -> [u8; 32] {
    let mut entry = [0u8; 32];
    entry[..11].copy_from_slice(&fat_name11(short_name));
    entry[11] = if is_dir { DIR_ATTR_DIRECTORY } else { 0x20 };
    entry[28..32].copy_from_slice(&size.to_le_bytes());
    entry
}
