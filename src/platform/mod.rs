pub mod icon_extractor;
pub mod icon_resample;
pub mod lnk_parser;
pub mod shell_launch;
pub mod single_instance;
pub mod startup;
pub mod tray;
pub mod win32_window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformEvent {
    ShowWindow,
    ExitApp,
}
