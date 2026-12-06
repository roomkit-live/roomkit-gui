use super::*;
use roomkit_tui::protocol::{Choice, ModelLibraryEntry as Entry};

fn library() -> (State, Host) {
    let mut snap = Snapshot::new("room", "RoomKit Code", Actor::new("code", "Code"));
    for command in ["agents", "models", "providers"] {
        snap.commands.push(CommandSpec::new(command, command));
    }
    let (mut s, host) = state(snap);
    let source = |brand, name: &str, runtime: &str, description: &str| {
        Choice::new(brand, format!("Browse {name}"))
            .with_description(description)
            .with_provider_brand(brand)
            .with_model_library(Entry::Source {
                name: name.into(),
                runtime: runtime.into(),
                available: true,
            })
    };
    s.apply(Event::Choices {
        conversation: "room".into(),
        command: "models".into(),
        title: "Model library".into(),
        choices: vec![
            source(
                "huggingface",
                "Hugging Face",
                "GGUF · llama.cpp",
                "Find language models and choose a GGUF variant.",
            ),
            source(
                "uzu",
                "Mirai",
                "Uzu",
                "Explore checkpoints for Apple silicon.",
            ),
            Choice::new("hf-local", "Installed · Hugging Face")
                .with_provider_brand("huggingface")
                .with_model_library(Entry::Installed),
            Choice::new("all", "Search all GGUF models")
                .with_provider_brand("huggingface")
                .with_model_library(Entry::SearchAll),
            Choice::new("uzu-local", "Installed · Mirai")
                .with_provider_brand("uzu")
                .with_model_library(Entry::Installed),
            Choice::new("transfers", "Downloads").with_model_library(Entry::Transfers),
        ],
    });
    (s, host)
}

#[test]
fn each_source_keeps_its_own_actions_at_both_widths() {
    for width in [520., 1240.] {
        let (s, host) = library();
        let mut rt = Runtime::new(s, crate::view::window, (width, 740.), Env::new(true, 1.));
        rt.frame(0.);
        for (label, arg) in [
            ("Installed · Hugging Face", "hf-local"),
            ("Installed · Mirai", "uzu-local"),
            ("Search all GGUF models", "all"),
            ("Downloads", "transfers"),
        ] {
            press_label(&mut rt, label);
            assert_eq!(
                host.try_recv().unwrap().command,
                crate::view::invoke("models", arg)
            );
        }
    }
}
