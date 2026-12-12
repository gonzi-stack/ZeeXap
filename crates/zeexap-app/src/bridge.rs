use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

use eframe::egui::Context;
use zeexap_core::commands::{Command, Event, WorkerMessage};
use zeexap_core::layout::AppPaths;
use zeexap_core::logging::AppLog;
use zeexap_core::settings::Settings;

use crate::worker;

pub struct Bridge {
    commands: Sender<WorkerMessage>,
    events: Receiver<Event>,
    start_error: Option<String>,
}

impl Bridge {
    pub fn spawn(paths: AppPaths, settings: Settings, log: AppLog, ctx: Context) -> Self {
        let (command_sender, command_receiver) = channel();
        let (event_sender, event_receiver) = channel();

        let spawn_result = std::thread::Builder::new()
            .name(String::from("zeexap-worker"))
            .spawn(move || worker::run(command_receiver, event_sender, paths, settings, log, ctx));

        match spawn_result {
            Ok(_) => Self {
                commands: command_sender,
                events: event_receiver,
                start_error: None,
            },
            Err(error) => Self {
                commands: command_sender,
                events: event_receiver,
                start_error: Some(format!("no se pudo iniciar el motor interno: {error}")),
            },
        }
    }

    pub fn start_error(&self) -> Option<&str> {
        self.start_error.as_deref()
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(WorkerMessage::Command(command));
    }

    pub fn sender(&self) -> Sender<WorkerMessage> {
        self.commands.clone()
    }

    pub fn request_shutdown(&self) {
        let _ = self
            .commands
            .send(WorkerMessage::Command(Command::Shutdown));
    }

    pub fn poll(&self) -> Vec<Event> {
        let mut events = Vec::new();
        loop {
            match self.events.try_recv() {
                Ok(event) => events.push(event),
                Err(TryRecvError::Empty) => return events,
                Err(TryRecvError::Disconnected) => return events,
            }
        }
    }
}
