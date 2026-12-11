use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub id: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct ImagePlacement {
    pub image_id: u32,
    pub col: usize,
    pub row: usize,
    pub cols: usize,
    pub rows: usize,
}

#[derive(Debug, Clone)]
pub enum KittyEvent {
    PutImage {
        image: DecodedImage,
        cols: Option<usize>,
        rows: Option<usize>,
    },
    DeleteAll,
    DeleteId(u32),
}

/// Streaming parser for Kitty Graphics Protocol APC sequences (`ESC _ G <kv>;<b64> ESC \`).
#[derive(Default)]
pub struct KittyGfxScanner {
    state: GfxState,
    buf: Vec<u8>,
    chunk_meta: Option<ChunkState>,
}

#[derive(Default, PartialEq)]
enum GfxState {
    #[default]
    Ground,
    Esc,
    ApcStart,
    ApcPayload,
    ApcEsc,
}

#[derive(Clone)]
struct ChunkState {
    id: u32,
    format: u32,
    width: u32,
    height: u32,
    action: char,
    cols: Option<usize>,
    rows: Option<usize>,
    b64_data: Vec<u8>,
}

impl KittyGfxScanner {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<KittyEvent> {
        let mut events = Vec::new();
        for &b in bytes {
            match self.state {
                GfxState::Ground => {
                    if b == 0x1b {
                        self.state = GfxState::Esc;
                    }
                }
                GfxState::Esc => {
                    if b == b'_' {
                        self.state = GfxState::ApcStart;
                    } else if b == 0x1b {
                        self.state = GfxState::Esc;
                    } else {
                        self.state = GfxState::Ground;
                    }
                }
                GfxState::ApcStart => {
                    if b == b'G' {
                        self.buf.clear();
                        self.state = GfxState::ApcPayload;
                    } else {
                        self.state = GfxState::Ground;
                    }
                }
                GfxState::ApcPayload => {
                    if b == 0x1b {
                        self.state = GfxState::ApcEsc;
                    } else if b == 0x07 {
                        if let Some(ev) = self.finish_apc() {
                            events.push(ev);
                        }
                        self.buf.clear();
                        self.state = GfxState::Ground;
                    } else if self.buf.len() < 16 * 1024 * 1024 {
                        self.buf.push(b);
                    } else {
                        self.buf.clear();
                        self.chunk_meta = None;
                        self.state = GfxState::Ground;
                    }
                }
                GfxState::ApcEsc => {
                    if b == b'\\' {
                        if let Some(ev) = self.finish_apc() {
                            events.push(ev);
                        }
                        self.buf.clear();
                        self.state = GfxState::Ground;
                    } else {
                        self.buf.clear();
                        self.state = GfxState::Ground;
                    }
                }
            }
        }
        events
    }

    fn finish_apc(&mut self) -> Option<KittyEvent> {
        let (meta_bytes, payload_bytes) = match self.buf.iter().position(|&b| b == b';') {
            Some(pos) => (&self.buf[..pos], &self.buf[pos + 1..]),
            None => (self.buf.as_slice(), &[][..]),
        };
        let meta_str = std::str::from_utf8(meta_bytes).ok()?;

        let mut action = 't';
        let mut id = 1u32;
        let mut format = 32u32;
        let mut width = 0u32;
        let mut height = 0u32;
        let mut more = false;
        let mut cols = None;
        let mut rows = None;
        let mut del_mode = None;

        for pair in meta_str.split(',') {
            if let Some((k, v)) = pair.split_once('=') {
                match k {
                    "a" => action = v.chars().next().unwrap_or('t'),
                    "i" => id = v.parse().unwrap_or(1),
                    "f" => format = v.parse().unwrap_or(32),
                    "s" => width = v.parse().unwrap_or(0),
                    "v" => height = v.parse().unwrap_or(0),
                    "m" => more = v == "1",
                    "c" => cols = v.parse().ok(),
                    "r" => rows = v.parse().ok(),
                    "d" => del_mode = v.chars().next(),
                    _ => {}
                }
            }
        }

        if action == 'd' {
            return match del_mode {
                Some('i') | Some('I') => Some(KittyEvent::DeleteId(id)),
                _ => Some(KittyEvent::DeleteAll),
            };
        }

        if let Some(mut chunk) = self.chunk_meta.take() {
            chunk.b64_data.extend_from_slice(payload_bytes);
            if more {
                self.chunk_meta = Some(chunk);
                return None;
            }
            return decode_chunk(chunk);
        }

        let chunk = ChunkState {
            id,
            format,
            width,
            height,
            action,
            cols,
            rows,
            b64_data: payload_bytes.to_vec(),
        };
        if more {
            self.chunk_meta = Some(chunk);
            return None;
        }
        decode_chunk(chunk)
    }
}

fn decode_chunk(chunk: ChunkState) -> Option<KittyEvent> {
    if !matches!(chunk.action, 't' | 'T' | 'p') || chunk.b64_data.is_empty() {
        return None;
    }
    let raw = B64.decode(&chunk.b64_data).ok()?;
    let (width, height, rgba) = match chunk.format {
        100 => {
            let img = image::load_from_memory_with_format(&raw, image::ImageFormat::Png).ok()?;
            let rgba_img = img.to_rgba8();
            (rgba_img.width(), rgba_img.height(), rgba_img.into_raw())
        }
        24 => {
            if chunk.width == 0 || chunk.height == 0 {
                return None;
            }
            let expected = (chunk.width * chunk.height * 3) as usize;
            if raw.len() < expected {
                return None;
            }
            let mut out = Vec::with_capacity((chunk.width * chunk.height * 4) as usize);
            for rgb in raw[..expected].chunks_exact(3) {
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            (chunk.width, chunk.height, out)
        }
        32 => {
            if chunk.width == 0 || chunk.height == 0 {
                return None;
            }
            let expected = (chunk.width * chunk.height * 4) as usize;
            if raw.len() < expected {
                return None;
            }
            (chunk.width, chunk.height, raw[..expected].to_vec())
        }
        _ => return None,
    };

    Some(KittyEvent::PutImage {
        image: DecodedImage {
            id: chunk.id,
            width,
            height,
            rgba,
        },
        cols: chunk.cols,
        rows: chunk.rows,
    })
}

#[derive(Default)]
pub struct KittyImageStore {
    pub images: HashMap<u32, DecodedImage>,
    pub placements: Vec<ImagePlacement>,
}

impl KittyImageStore {
    pub fn apply(&mut self, event: KittyEvent, cursor_col: usize, cursor_row: usize) {
        match event {
            KittyEvent::PutImage { image, cols, rows } => {
                let id = image.id;
                let c = cols.unwrap_or(((image.width as f32 / 9.0).ceil() as usize).max(1));
                let r = rows.unwrap_or(((image.height as f32 / 18.0).ceil() as usize).max(1));
                self.images.insert(id, image);
                self.placements.retain(|p| p.image_id != id);
                self.placements.push(ImagePlacement {
                    image_id: id,
                    col: cursor_col,
                    row: cursor_row,
                    cols: c,
                    rows: r,
                });
            }
            KittyEvent::DeleteAll => {
                self.images.clear();
                self.placements.clear();
            }
            KittyEvent::DeleteId(id) => {
                self.images.remove(&id);
                self.placements.retain(|p| p.image_id != id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chunked_rgba_kitty_image() {
        let mut scanner = KittyGfxScanner::default();
        // 1x1 red pixel RGBA = [255, 0, 0, 255] -> base64 "/wAA/w=="
        let seq = b"\x1b_Ga=T,f=32,s=1,v=1,i=7,m=1;/wAA\x1b\\\x1b_Gm=0;/w==\x1b\\";
        let events = scanner.feed(seq);
        assert_eq!(events.len(), 1);
        match &events[0] {
            KittyEvent::PutImage { image, .. } => {
                assert_eq!(image.id, 7);
                assert_eq!(image.width, 1);
                assert_eq!(image.height, 1);
                assert_eq!(image.rgba, vec![255, 0, 0, 255]);
            }
            _ => panic!("expected PutImage"),
        }
    }
}
