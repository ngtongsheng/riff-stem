//! Which question comes next, and the `separate` arguments the answers stand for (P8, D7, D8).

use std::path::Path;

use clap::ValueEnum;
use sstem_batch::FormatChoice;
use sstem_batch::settings::Setting;
use sstem_core::{DEFAULT_AGGRESSION, DEFAULT_WINDOW};
use sstem_runtime::{ChunkParams, ModelEntry, Registry};

use super::question::{Check, Choice, Kind, Question, Reply, Topic};
use crate::cli::FormatArg;

/// The output folder `separate` uses without `--out`.
const CURRENT_DIR: &str = ".";
/// The keep choice that needs no `--stems`.
const BOTH: &str = "both";

/// What the questions depend on besides the answers.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    pub registry: &'a Registry,
    /// The folders of the last guided run (D6).
    pub last_input_dir: Option<&'a Path>,
    pub last_output_dir: Option<&'a Path>,
}

/// The answers so far.
#[derive(Debug)]
pub struct Wizard<'a> {
    context: &'a Context<'a>,
    replies: Vec<(Topic, Reply)>,
}

impl<'a> Wizard<'a> {
    pub fn new(context: &'a Context<'a>) -> Self {
        Self {
            context,
            replies: Vec::new(),
        }
    }

    /// The first question without an answer; `None` when the run is fully described.
    pub fn next_question(&self) -> Option<Question> {
        self.questions()
            .into_iter()
            .find(|question| self.reply(question.topic).is_none())
    }

    /// Records the reply, or says why it cannot be used.
    pub fn answer(&mut self, question: &Question, reply: Reply) -> Result<(), String> {
        let reply = question.accept(reply)?;
        self.replies.retain(|(topic, _)| *topic != question.topic);
        self.replies.push((question.topic, reply));
        Ok(())
    }

    /// The arguments after `sstem`, without the flags left at their default.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec!["separate".to_owned()];
        for question in self.questions() {
            if let Some(reply) = self.reply(question.topic) {
                args.extend(self.flags(&question, reply));
            }
        }
        args
    }

    /// Every question that applies, as far as the answers tell.
    fn questions(&self) -> Vec<Question> {
        let mut questions = vec![
            input(self.context.last_input_dir),
            out(self.context.last_output_dir),
            format(),
            method(self.context.registry),
        ];
        let models = self.method_models();
        if models.len() > 1 {
            questions.push(model(&models));
        }
        if let Some(model) = self.model() {
            questions.extend(method_settings(model));
            questions.extend([keep(model), gpu(), sample(), save_as()]);
        }
        questions
    }

    fn reply(&self, topic: Topic) -> Option<&Reply> {
        self.replies
            .iter()
            .find(|(answered, _)| *answered == topic)
            .map(|(_, reply)| reply)
    }

    /// The models of the chosen method; none before it is chosen.
    fn method_models(&self) -> Vec<&'a ModelEntry> {
        let Some(Reply::Choice(arch)) = self.reply(Topic::Method) else {
            return Vec::new();
        };
        models_of(self.context.registry, arch)
    }

    fn model(&self) -> Option<&'a ModelEntry> {
        let models = self.method_models();
        match (models.as_slice(), self.reply(Topic::Model)) {
            ([only], _) => Some(only),
            (_, Some(Reply::Choice(id))) => models.into_iter().find(|model| model.id == *id),
            _ => None,
        }
    }

    fn flags(&self, question: &Question, reply: &Reply) -> Vec<String> {
        let value = match reply {
            Reply::Text(value) | Reply::Choice(value) => value.as_str(),
            Reply::Confirm(_) => "",
        };
        match question.topic {
            Topic::Input => vec![value.to_owned()],
            // The question's default can be the last folder, which still needs the flag.
            Topic::Out if value == CURRENT_DIR => Vec::new(),
            Topic::Out => flag("--out", value),
            Topic::Method => self.model().map(model_flag).unwrap_or_default(),
            // Part of the method's flag.
            Topic::Model => Vec::new(),
            _ if question.default_reply().as_ref() == Some(reply) => Vec::new(),
            Topic::Format => flag("--format", value),
            Topic::Overlap => flag("--overlap", value),
            Topic::Denoise => vec!["--denoise".to_owned()],
            Topic::Window => flag("--window", value),
            Topic::Aggression => flag("--aggression", value),
            Topic::Tta => vec!["--tta".to_owned()],
            Topic::PostProcess => vec!["--post-process".to_owned()],
            Topic::Keep => flag("--stems", value),
            Topic::Gpu => flag("--device", "cpu"),
            Topic::Sample => vec!["--sample".to_owned()],
            Topic::SaveAs => flag("--save-as", value),
        }
    }
}

/// The settings a model's method has. A new method adds its questions here and their flags in `Wizard::flags`.
fn method_settings(model: &ModelEntry) -> Vec<Question> {
    match &model.chunk {
        ChunkParams::Mdx(chunk) => vec![overlap(chunk.overlap), denoise()],
        ChunkParams::Roformer(_) => Vec::new(),
        ChunkParams::Vr(_) => vec![window(), aggression(), tta(), post_process()],
    }
}

fn method_label(model: &ModelEntry) -> &'static str {
    match &model.chunk {
        ChunkParams::Mdx(_) => "MDX-Net",
        ChunkParams::Roformer(_) => "Mel-Band RoFormer",
        ChunkParams::Vr(_) => "VR Architecture",
    }
}

fn models_of<'a>(registry: &'a Registry, arch: &str) -> Vec<&'a ModelEntry> {
    registry
        .models()
        .iter()
        .filter(|model| model.arch == arch)
        .collect()
}

fn model_flag(model: &ModelEntry) -> Vec<String> {
    match &model.preset {
        Some(preset) if *preset == Setting::default().model => Vec::new(),
        Some(preset) => flag("--preset", preset),
        None => flag("--model", &model.id),
    }
}

pub(super) fn flag(name: &str, value: &str) -> Vec<String> {
    // As its own argument, a value with a leading dash would read as a flag.
    if value.starts_with('-') {
        vec![format!("{name}={value}")]
    } else {
        vec![name.to_owned(), value.to_owned()]
    }
}

fn question(topic: Topic, text: &str, hint: impl Into<String>, kind: Kind) -> Question {
    Question {
        topic,
        text: text.to_owned(),
        hint: hint.into(),
        kind,
    }
}

fn input(last_dir: Option<&Path>) -> Question {
    let hint = match last_dir {
        Some(dir) => format!(
            "a file, a glob or a URL; a bare name is also looked up in {}",
            dir.display()
        ),
        None => "a file, a glob or a URL".to_owned(),
    };
    let kind = Kind::Text {
        default: None,
        check: Check::Input {
            last_dir: last_dir.map(Path::to_path_buf),
        },
    };
    question(Topic::Input, "What should be separated?", hint, kind)
}

fn out(last_dir: Option<&Path>) -> Question {
    let default = last_dir.map_or(CURRENT_DIR.to_owned(), |dir| dir.display().to_string());
    let kind = Kind::Text {
        default: Some(default),
        check: Check::Folder,
    };
    question(
        Topic::Out,
        "Output folder",
        "`.` is the current folder",
        kind,
    )
}

fn format() -> Question {
    let formats = FormatArg::value_variants();
    let default = Setting::default().format;
    let default = formats
        .iter()
        .find(|&&format| FormatChoice::from(format) == default)
        .map_or_else(String::new, |&format| format_value(format));
    let choices = formats
        .iter()
        .map(|&format| {
            let hint = match format {
                FormatArg::Wav => "32-bit float",
                FormatArg::Flac => "24-bit, lossless",
                FormatArg::Mp3 => "320 kbps",
                FormatArg::M4a => "AAC 256 kbps",
            };
            let value = format_value(format);
            Choice {
                label: value.to_uppercase(),
                value,
                hint: hint.to_owned(),
            }
        })
        .collect();
    let kind = Kind::Choice {
        choices,
        default,
        filterable: false,
    };
    question(Topic::Format, "Output format", "", kind)
}

fn format_value(format: FormatArg) -> String {
    // No variant is skipped, so each has a value.
    format
        .to_possible_value()
        .map(|value| value.get_name().to_owned())
        .unwrap_or_default()
}

/// One choice per architecture in registry order, the default model's first (D7).
fn method(registry: &Registry) -> Question {
    let mut firsts: Vec<&ModelEntry> = Vec::new();
    let default = registry.find(&Setting::default().model).ok();
    for model in default.into_iter().chain(registry.models()) {
        if firsts.iter().all(|first| first.arch != model.arch) {
            firsts.push(model);
        }
    }
    let choices: Vec<Choice> = firsts
        .into_iter()
        .map(|first| {
            let models = models_of(registry, &first.arch);
            let count = match models.len() {
                1 => "1 model".to_owned(),
                n => format!("{n} models"),
            };
            let presets = models.iter().filter_map(|model| model.preset.as_deref());
            let hint = std::iter::once(count)
                .chain(presets.map(|preset| format!("preset {preset}")))
                .collect::<Vec<_>>()
                .join(", ");
            Choice {
                value: first.arch.clone(),
                label: method_label(first).to_owned(),
                hint,
            }
        })
        .collect();
    let kind = Kind::Choice {
        default: first_value(&choices),
        choices,
        filterable: false,
    };
    question(Topic::Method, "Method", "", kind)
}

fn model(models: &[&ModelEntry]) -> Question {
    let choices: Vec<Choice> = models
        .iter()
        .map(|model| {
            let stems = model.stems.join(" + ");
            // The filter only searches labels, and the id is what `models list` and `--model` show.
            let label = match &model.name {
                Some(name) if *name != model.id => format!("{name} ({})", model.id),
                _ => model.id.clone(),
            };
            Choice {
                value: model.id.clone(),
                label,
                hint: match &model.preset {
                    Some(preset) => format!("preset {preset}, {stems}"),
                    None => stems,
                },
            }
        })
        .collect();
    let default = models
        .iter()
        .find(|model| model.preset.is_some())
        .map_or_else(|| first_value(&choices), |model| model.id.clone());
    let kind = Kind::Choice {
        choices,
        default,
        filterable: true,
    };
    question(Topic::Model, "Model", "type to filter", kind)
}

fn overlap(own: f64) -> Question {
    let kind = Kind::Text {
        default: Some(own.to_string()),
        check: Check::Overlap,
    };
    question(
        Topic::Overlap,
        "Chunk overlap",
        "0 to 0.99; higher is slower and smoother",
        kind,
    )
}

fn denoise() -> Question {
    let kind = Kind::Confirm { default: false };
    question(Topic::Denoise, "Denoise?", "takes twice the time", kind)
}

fn window() -> Question {
    let choices = [320, 512, 1024]
        .map(|frames: u32| Choice {
            value: frames.to_string(),
            label: frames.to_string(),
            hint: String::new(),
        })
        .into();
    let kind = Kind::Choice {
        choices,
        default: DEFAULT_WINDOW.to_string(),
        filterable: false,
    };
    question(Topic::Window, "Window size", "smaller is slower", kind)
}

fn aggression() -> Question {
    let kind = Kind::Text {
        default: Some(DEFAULT_AGGRESSION.to_string()),
        check: Check::Aggression,
    };
    question(
        Topic::Aggression,
        "Aggression",
        "-100 to 100; higher extracts more of the model's own stem",
        kind,
    )
}

fn tta() -> Question {
    let kind = Kind::Confirm { default: false };
    question(
        Topic::Tta,
        "Test-time augmentation?",
        "takes twice the time",
        kind,
    )
}

fn post_process() -> Question {
    let kind = Kind::Confirm { default: false };
    question(
        Topic::PostProcess,
        "Post-process?",
        "removes leftovers in long passages of the model's own stem",
        kind,
    )
}

fn keep(model: &ModelEntry) -> Question {
    let both = Choice {
        value: BOTH.to_owned(),
        label: "Both".to_owned(),
        hint: model.stems.join(" + "),
    };
    let single = model.stems.iter().map(|stem| Choice {
        value: stem.clone(),
        label: format!("Only {stem}"),
        hint: String::new(),
    });
    let kind = Kind::Choice {
        choices: std::iter::once(both).chain(single).collect(),
        default: BOTH.to_owned(),
        filterable: false,
    };
    question(Topic::Keep, "Stems to keep", "", kind)
}

fn gpu() -> Question {
    let kind = Kind::Confirm { default: true };
    question(
        Topic::Gpu,
        "Use the GPU?",
        "falls back to the CPU when there is none",
        kind,
    )
}

fn sample() -> Question {
    let kind = Kind::Confirm { default: false };
    question(
        Topic::Sample,
        "Only a 30 s sample?",
        "from the middle of the track",
        kind,
    )
}

fn save_as() -> Question {
    let kind = Kind::Text {
        default: Some(String::new()),
        check: Check::SettingsName,
    };
    question(
        Topic::SaveAs,
        "Save these settings as",
        "a name for --settings; blank does not save",
        kind,
    )
}

fn first_value(choices: &[Choice]) -> String {
    choices
        .first()
        .map(|choice| choice.value.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use clap::Parser;
    use sstem_batch::DeviceChoice;

    use super::*;
    use crate::cli::{Cli, Command, SeparateArgs};
    use crate::run_options;
    use crate::wizard;

    const URL: &str = "https://example.com/watch?v=1&t=2";
    const ALWAYS_FIRST: [Topic; 4] = [Topic::Input, Topic::Out, Topic::Format, Topic::Method];
    const ALWAYS_LAST: [Topic; 4] = [Topic::Keep, Topic::Gpu, Topic::Sample, Topic::SaveAs];

    fn text(value: &str) -> Reply {
        Reply::Text(value.to_owned())
    }

    fn choice(value: &str) -> Reply {
        Reply::Choice(value.to_owned())
    }

    /// A run that answers `URL`, then `script` by topic, and accepts every other default.
    fn guided(
        script: &[(Topic, Reply)],
        last_output_dir: Option<&Path>,
    ) -> (Vec<Question>, Vec<String>) {
        let registry = Registry::embedded().unwrap();
        let context = Context {
            registry: &registry,
            last_input_dir: None,
            last_output_dir,
        };
        let mut asked = Vec::new();
        let args = wizard::run(&context, |question, rejected| {
            assert_eq!(rejected, None, "{:?}", question.topic);
            asked.push(question.clone());
            let scripted = script.iter().find(|(topic, _)| *topic == question.topic);
            Ok::<_, Infallible>(match scripted {
                Some((_, reply)) => reply.clone(),
                None => question.default_reply().unwrap_or_else(|| text(URL)),
            })
        });
        let Ok(args) = args;
        (asked, args)
    }

    fn topics(questions: &[Question]) -> Vec<Topic> {
        questions.iter().map(|question| question.topic).collect()
    }

    fn parsed(args: &[String]) -> SeparateArgs {
        let argv = std::iter::once("sstem").chain(args.iter().map(String::as_str));
        match Cli::try_parse_from(argv).unwrap().command {
            Some(Command::Separate(args)) => *args,
            other => panic!("parsed {other:?}"),
        }
    }

    #[test]
    fn accepting_every_default_is_a_plain_separate() {
        let (asked, args) = guided(&[], None);
        // `best` is its method's only model and has no settings.
        assert_eq!(topics(&asked), [ALWAYS_FIRST, ALWAYS_LAST].concat());
        assert_eq!(args, ["separate", URL]);
        let run = run_options::prepare(parsed(&args)).unwrap();
        assert_eq!(run.setting, Setting::default());
        assert!(!run.sample);
    }

    #[test]
    fn the_method_choices_are_one_per_architecture() {
        let (asked, _) = guided(&[], None);
        let method = asked.iter().find(|q| q.topic == Topic::Method).unwrap();
        let Kind::Choice { choices, .. } = &method.kind else {
            panic!("{method:?}");
        };
        let values: Vec<&str> = choices.iter().map(|c| c.value.as_str()).collect();
        assert_eq!(values, ["mel-band-roformer", "mdx-net", "vr"]);
        assert_eq!(choices[2].label, "VR Architecture");
    }

    #[test]
    fn an_mdx_run_asks_for_the_model_and_its_settings() {
        let script = [
            (Topic::Out, text("\"my stems\"")),
            (Topic::Format, choice("mp3")),
            (Topic::Method, choice("mdx-net")),
            (Topic::Model, choice("UVR-MDX-NET-Voc_FT")),
            (Topic::Overlap, text("0.5")),
            (Topic::Denoise, Reply::Confirm(true)),
            (Topic::Keep, choice("vocals")),
            (Topic::Gpu, Reply::Confirm(false)),
            (Topic::Sample, Reply::Confirm(true)),
            (Topic::SaveAs, text("-kara")),
        ];
        let (asked, args) = guided(&script, None);
        let mdx = [Topic::Model, Topic::Overlap, Topic::Denoise];
        assert_eq!(
            topics(&asked),
            [&ALWAYS_FIRST[..], &mdx, &ALWAYS_LAST].concat()
        );

        let mut args = parsed(&args);
        assert_eq!(args.save_as.take().as_deref(), Some("-kara"));
        let run = run_options::prepare(args).unwrap();
        assert_eq!(run.inputs, [URL]);
        assert!(run.sample);
        let expected = Setting {
            out: Some("my stems".into()),
            format: FormatChoice::Mp3,
            model: "UVR-MDX-NET-Voc_FT".to_owned(),
            stems: Some(vec!["vocals".to_owned()]),
            overlap: Some(0.5),
            denoise: true,
            device: DeviceChoice::Cpu,
            ..Setting::default()
        };
        assert_eq!(run.setting, expected);
    }

    const VR_SETTINGS: [Topic; 5] = [
        Topic::Model,
        Topic::Window,
        Topic::Aggression,
        Topic::Tta,
        Topic::PostProcess,
    ];

    #[test]
    fn a_vr_run_asks_for_the_model_and_its_settings() {
        let script = [
            (Topic::Method, choice("vr")),
            (Topic::Model, choice("UVR-DeNoise-Lite")),
            (Topic::Window, choice("512")),
            (Topic::Aggression, text("-5")),
            (Topic::Tta, Reply::Confirm(true)),
            (Topic::PostProcess, Reply::Confirm(true)),
        ];
        let (asked, args) = guided(&script, None);
        assert_eq!(
            topics(&asked),
            [&ALWAYS_FIRST[..], &VR_SETTINGS, &ALWAYS_LAST].concat()
        );
        let run = run_options::prepare(parsed(&args)).unwrap();
        let expected = Setting {
            model: "UVR-DeNoise-Lite".to_owned(),
            window: Some(512),
            aggression: Some(-5),
            tta: true,
            post_process: true,
            ..Setting::default()
        };
        assert_eq!(run.setting, expected);
    }

    #[test]
    fn the_vr_defaults_add_no_flag() {
        let script = [
            (Topic::Method, choice("vr")),
            (Topic::Model, choice("UVR-DeNoise-Lite")),
        ];
        let (_, args) = guided(&script, None);
        assert_eq!(args, ["separate", URL, "--model", "UVR-DeNoise-Lite"]);
    }

    #[test]
    fn the_mdx_defaults_are_the_fast_preset() {
        let (_, args) = guided(&[(Topic::Method, choice("mdx-net"))], None);
        assert_eq!(args, ["separate", URL, "--preset", "fast"]);
    }

    #[test]
    fn the_last_output_folder_is_the_default_and_needs_its_flag() {
        let last = Path::new("last-stems");
        let (_, args) = guided(&[], Some(last));
        assert_eq!(args, ["separate", URL, "--out", "last-stems"]);
        let (_, args) = guided(&[(Topic::Out, text("."))], Some(last));
        assert_eq!(args, ["separate", URL]);
    }

    #[test]
    fn every_model_can_be_filtered_by_its_id() {
        let (asked, _) = guided(&[(Topic::Method, choice("mdx-net"))], None);
        let model = asked.iter().find(|q| q.topic == Topic::Model).unwrap();
        let Kind::Choice { choices, .. } = &model.kind else {
            panic!("{model:?}");
        };
        for c in choices {
            assert!(c.label.contains(&c.value), "{}: {}", c.value, c.label);
        }
        let kara = choices
            .iter()
            .find(|c| c.value == "UVR_MDXNET_KARA_2")
            .unwrap();
        assert_eq!(kara.label, "UVR-MDX-NET Karaoke 2 (UVR_MDXNET_KARA_2)");
    }

    #[test]
    fn the_keep_choices_are_the_models_own_stems() {
        let script = [
            (Topic::Method, choice("mdx-net")),
            (Topic::Model, choice("Reverb_HQ_By_FoxJoy")),
            (Topic::Keep, choice("no_reverb")),
        ];
        let (asked, args) = guided(&script, None);
        let keep = asked.iter().find(|q| q.topic == Topic::Keep).unwrap();
        let Kind::Choice { choices, .. } = &keep.kind else {
            panic!("{keep:?}");
        };
        let values: Vec<&str> = choices.iter().map(|c| c.value.as_str()).collect();
        assert_eq!(values, ["both", "reverb", "no_reverb"]);
        assert_eq!(parsed(&args).stems, Some(vec!["no_reverb".to_owned()]));
    }

    #[test]
    fn a_rejected_reply_asks_the_same_question_with_the_reason() {
        let registry = Registry::embedded().unwrap();
        let context = Context {
            registry: &registry,
            last_input_dir: None,
            last_output_dir: None,
        };
        let mut replies = vec![
            (Topic::Input, text("-")),
            (Topic::Input, text(URL)),
            (Topic::Method, choice("nope")),
            (Topic::Method, choice("mdx-net")),
            (Topic::Overlap, text("2")),
            (Topic::Overlap, text("0.1")),
        ];
        let mut reasons = Vec::new();
        let args = wizard::run(&context, |question, rejected| {
            reasons.extend(rejected.map(|reason| (question.topic, reason.to_owned())));
            let next = replies
                .iter()
                .position(|(topic, _)| *topic == question.topic);
            next.map(|i| replies.remove(i).1)
                .or_else(|| question.default_reply())
                .ok_or("no reply left")
        });
        let args = args.unwrap();
        assert_eq!(
            args,
            ["separate", URL, "--preset", "fast", "--overlap", "0.1"]
        );
        let rejected: Vec<Topic> = reasons.iter().map(|(topic, _)| *topic).collect();
        assert_eq!(rejected, [Topic::Input, Topic::Method, Topic::Overlap]);
        assert!(reasons[2].1.contains("0.99"), "{reasons:?}");
    }

    #[test]
    fn a_failed_prompt_stops_the_run() {
        let registry = Registry::embedded().unwrap();
        let context = Context {
            registry: &registry,
            last_input_dir: None,
            last_output_dir: None,
        };
        let stopped = wizard::run(&context, |_, _| Err::<Reply, _>("cancelled"));
        assert_eq!(stopped, Err("cancelled"));
    }
}
