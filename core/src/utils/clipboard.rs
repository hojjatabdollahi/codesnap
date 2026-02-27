use anyhow::{anyhow, Error};
use arboard::ImageData;
#[cfg(target_os = "linux")]
use std::io::Write;
#[cfg(target_os = "linux")]
use std::process::Command;

pub struct Clipboard {
    #[cfg(not(target_os = "linux"))]
    aboard_clipboard: arboard::Clipboard,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Clipboard {
    pub fn new() -> Result<Self> {
        Ok(Self {
            #[cfg(not(target_os = "linux"))]
            aboard_clipboard: arboard::Clipboard::new()?,
        })
    }

    pub fn set_image(&mut self, image_data: ImageData) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            // Convert RGBA data to PNG format
            let image_buffer = image::RgbaImage::from_raw(
                image_data.width as u32,
                image_data.height as u32,
                image_data.bytes.to_vec(),
            )
            .ok_or_else(|| anyhow!("Failed to create image buffer"))?;

            let dynamic_image = image::DynamicImage::ImageRgba8(image_buffer);

            match std::env::var("XDG_SESSION_TYPE").ok() {
                Some(x) if x == "wayland" => {
                    let mut command = Command::new("wl-copy")
                        .args(["--type", "image/png"])
                        .stdin(std::process::Stdio::piped())
                        .spawn()?;

                    let mut cursor = std::io::Cursor::new(Vec::new());
                    dynamic_image.write_to(&mut cursor, image::ImageFormat::Png)?;

                    {
                        let stdin = command.stdin.as_mut().unwrap();
                        stdin.write_all(cursor.get_ref())?;
                    }

                    // Drop stdin by taking it, then detach the process.
                    // wl-copy stays alive to serve clipboard content, so we
                    // must not .wait() or the caller will hang indefinitely.
                    drop(command.stdin.take());
                }
                _ => {
                    let mut temp = tempfile::NamedTempFile::new()?;
                    dynamic_image.write_to(&mut temp, image::ImageFormat::Png)?;

                    Command::new("xclip")
                        .args([
                            "-sel",
                            "clip",
                            "-t",
                            "image/png",
                            temp.path().to_str().unwrap(),
                        ])
                        .status()
                        .map_err(|e| anyhow!("Failed to copy image to clipboard: {} (Tip: do you have xclip installed?)", e))?;
                }
            };
        }

        #[cfg(not(target_os = "linux"))]
        self.aboard_clipboard.set_image(image_data)?;

        Ok(())
    }

    pub fn set_text(&mut self, text: &str) -> Result<()> {
        #[cfg(target_os = "linux")]
        {
            match std::env::var("XDG_SESSION_TYPE").ok() {
                Some(x) if x == "wayland" => {
                    let mut command = Command::new("wl-copy")
                        .stdin(std::process::Stdio::piped())
                        .spawn()?;

                    {
                        let stdin = command.stdin.as_mut().unwrap();
                        stdin.write_all(text.as_bytes())?;
                    }

                    // Don't .wait() — wl-copy stays alive to serve clipboard
                    // content and would block indefinitely.
                    drop(command.stdin.take());
                }
                _ => {
                    let mut command = Command::new("xclip")
                        .args(["-sel", "clip"])
                        .stdin(std::process::Stdio::piped())
                        .spawn()?;

                    {
                        let stdin = command.stdin.as_mut().unwrap();
                        stdin.write_all(text.as_bytes())?;
                    }

                    command.wait()
                        .map_err(|e| anyhow!("Failed to copy text to clipboard: {} (Tip: do you have xclip installed?)", e))?;
                }
            };
        }

        #[cfg(not(target_os = "linux"))]
        self.aboard_clipboard.set_text(text)?;

        Ok(())
    }

    pub fn read(&mut self) -> Result<String> {
        #[cfg(target_os = "linux")]
        {
            match std::env::var("XDG_SESSION_TYPE").ok() {
                Some(x) if x == "wayland" => {
                    let output = Command::new("wl-paste").output()?;
                    Ok(String::from_utf8(output.stdout)?)
                }
                _ => {
                    let output = Command::new("xclip")
                        .args(["-sel", "clip", "-o"])
                        .output()?;
                    Ok(String::from_utf8(output.stdout)?)
                }
            }
        }

        #[cfg(not(target_os = "linux"))]
        self.aboard_clipboard.get_text()
    }
}
