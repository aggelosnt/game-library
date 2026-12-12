use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

pub enum TexState {
    Loading,
    /// `None` means the image failed to load — cached so we don't retry every frame.
    Ready(Option<egui::TextureHandle>),
}

pub struct CoverLoader {
    tx: Sender<(String, u32, u32)>,
    rx: Receiver<(String, Option<egui::ColorImage>)>,
    inflight: HashSet<String>,
}

impl CoverLoader {
    pub fn new() -> Self {
        let (tx_req, rx_req) = mpsc::channel::<(String, u32, u32)>();
        let (tx_res, rx_res) = mpsc::channel::<(String, Option<egui::ColorImage>)>();

        thread::spawn(move || {
            while let Ok((path, w, h)) = rx_req.recv() {
                let img = decode(&path, w, h);
                if tx_res.send((path, img)).is_err() {
                    break;
                }
            }
        });

        Self {
            tx: tx_req,
            rx: rx_res,
            inflight: HashSet::new(),
        }
    }

    /// Returns `true` if the request was queued (or was already in flight).
    pub fn request(&mut self, path: &str) -> bool {
        if self.inflight.contains(path) {
            return true;
        }
        self.inflight.insert(path.to_string());
        if self
            .tx
            .send((path.to_string(), crate::CARD_W_PX, crate::CARD_H_PX))
            .is_err()
        {
            self.inflight.remove(path);
            return false;
        }
        true
    }

    /// Drain completed loads, uploading them via `ctx`. Returns `true` if anything changed.
    pub fn poll(
        &mut self,
        ctx: &egui::Context,
        textures: &mut HashMap<String, TexState>,
    ) -> bool {
        let mut any = false;
        loop {
            match self.rx.try_recv() {
                Ok((path, maybe_img)) => {
                    self.inflight.remove(&path);
                    if let Some(TexState::Loading) = textures.get(&path) {
                        let handle = maybe_img
                            .map(|ci| ctx.load_texture(&path, ci, egui::TextureOptions::LINEAR));
                        textures.insert(path, TexState::Ready(handle));
                        any = true;
                    }
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        any
    }
}

fn decode(path: &str, w: u32, h: u32) -> Option<egui::ColorImage> {
    let img = image::open(path).ok()?;
    let rgba = img
        .resize_exact(w, h, image::imageops::FilterType::Triangle)
        .to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}