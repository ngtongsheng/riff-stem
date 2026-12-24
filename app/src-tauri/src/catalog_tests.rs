//! The catalog on the real registry and an empty or hand-filled temp cache: nothing is downloaded.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::sync::mpsc;

use sstem_runtime::{Cache, Device, Precision, Registry};
use tempfile::TempDir;

use crate::app_settings;
use crate::cache_use::{CacheGate, CacheUse};
use crate::catalog::{self, CatalogModel, Group};
use crate::model_download::Downloads;
use crate::preview_fixture::assert_preview;
use crate::queue::Queue;
use crate::song_source::Source;
use crate::split_settings::SplitSettings;

struct Temp {
    dir: TempDir,
    cache: Cache,
    registry: Registry,
}

impl Temp {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache::new(dir.path().join("cache"));
        Self {
            dir,
            cache,
            registry: Registry::embedded().unwrap(),
        }
    }

    fn list(&self, device: Device) -> Vec<CatalogModel> {
        catalog::list(&self.cache, &self.registry, device)
    }

    /// An empty file of the right size stands for a downloaded ONNX model.
    fn put_on_disk(&self, id: &str, precision: Precision) {
        let model = self.registry.get(id).unwrap();
        let file = &model.files[&precision];
        let dir = self.cache.models().join(id);
        fs::create_dir_all(&dir).unwrap();
        let created = File::create(dir.join(&file.file)).unwrap();
        created.set_len(file.size).unwrap();
    }

    fn queue(&self) -> Queue {
        let (window, _) = mpsc::channel();
        let settings = self.dir.path().join(app_settings::FILE);
        Queue::new(settings, self.dir.path().join("stems"), window)
    }
}

fn find<'a>(catalog: &'a [CatalogModel], id: &str) -> &'a CatalogModel {
    catalog.iter().find(|model| model.id == id).unwrap()
}

fn select(queue: &Queue, model: &str) {
    let settings = SplitSettings {
        model: model.to_owned(),
        ..SplitSettings::default()
    };
    queue.set_split_settings(settings).unwrap();
}

#[test]
fn every_model_has_one_unique_name_and_no_name_is_left_over() {
    let registry = Registry::embedded().unwrap();
    let text = include_str!("../model-names.json");
    let names: HashMap<String, String> = serde_json::from_str(text).unwrap();
    for model in registry.models() {
        // A repeated key would be lost in the map.
        let key = format!("\"{}\":", model.id);
        assert_eq!(text.matches(&key).count(), 1, "{}", model.id);
        assert!(!names[&model.id].trim().is_empty(), "{}", model.id);
    }
    assert_eq!(names.len(), registry.models().len());
    let unique: HashSet<_> = names.values().collect();
    assert_eq!(unique.len(), names.len());
}

#[test]
fn sub_lines_and_stem_names() {
    let catalog = Temp::new().list(Device::Cuda);
    let shown = |id: &str| {
        let model = find(&catalog, id);
        let stems: Vec<_> = model
            .stems
            .iter()
            .map(|stem| (stem.name.as_str(), stem.label.as_str()))
            .collect();
        (model.sub_line.as_str(), stems)
    };
    assert_eq!(
        shown("6_HP-Karaoke-UVR"),
        (
            "Instrumental, vocals · 127 MB",
            vec![("vocals", "Vocals"), ("instrumental", "Backing")]
        )
    );
    assert_eq!(
        shown("kuielab_a_drums"),
        (
            "Drums, no drums · 30 MB",
            vec![("drums", "Drums"), ("no_drums", "No drums")]
        )
    );
    assert_eq!(
        shown("UVR-De-Echo-Normal"),
        (
            "No echo, echo · 127 MB",
            vec![("no_echo", "No echo"), ("echo", "Echo")]
        )
    );
    assert_eq!(
        shown("mel-roformer-vocals"),
        (
            "Vocals, instrumental · 458 MB",
            vec![("vocals", "Vocals"), ("instrumental", "Backing")]
        )
    );
}

#[test]
fn size_and_disk_state_are_of_the_file_this_machine_would_use() {
    let temp = Temp::new();
    temp.put_on_disk("mdx-kuielab-a-vocals", Precision::Fp32);
    let fast = |device| {
        let catalog = temp.list(device);
        let model = find(&catalog, "mdx-kuielab-a-vocals");
        (model.sub_line.clone(), model.on_disk)
    };
    assert_eq!(
        fast(Device::Cpu),
        ("Vocals, instrumental · 30 MB".to_owned(), true)
    );
    assert_eq!(
        fast(Device::Cuda),
        ("Vocals, instrumental · 15 MB".to_owned(), false)
    );
}

#[test]
fn after_a_clear_no_model_is_on_disk_and_a_users_file_is_still_there() {
    let temp = Temp::new();
    temp.put_on_disk("mdx-kuielab-a-vocals", Precision::Fp32);
    let own = temp.cache.root().join("notes.txt");
    fs::write(&own, "mine").unwrap();
    let on_disk = || temp.list(Device::Cpu).iter().any(|model| model.on_disk);
    assert!(on_disk());

    let cleared = CacheGate::default()
        .clear(|| temp.cache.clear_parts())
        .unwrap();

    assert_eq!(cleared.kept, []);
    assert!(!on_disk());
    assert_eq!(fs::read(&own).unwrap(), b"mine");
}

#[test]
fn groups_lead_with_the_drawn_models() {
    let catalog = Temp::new().list(Device::Cpu);
    let group = |group| {
        catalog
            .iter()
            .filter(|model| model.group == group)
            .map(|model| model.id.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        group(Group::Presets),
        ["mel-roformer-vocals", "mdx-kuielab-a-vocals"]
    );
    let mdx = group(Group::MdxNet);
    assert_eq!(
        mdx[..6],
        [
            "UVR-MDX-NET-Voc_FT",
            "UVR-MDX-NET-Inst_HQ_5",
            "UVR_MDXNET_KARA_2",
            "Reverb_HQ_By_FoxJoy",
            "kuielab_a_drums",
            "kuielab_a_bass",
        ]
    );
    let vr = group(Group::Vr);
    assert_eq!(
        vr[..4],
        [
            "6_HP-Karaoke-UVR",
            "UVR-De-Echo-Normal",
            "UVR-DeNoise-Lite",
            "17_HP-Wind_Inst-UVR",
        ]
    );
    assert_eq!(2 + mdx.len() + vr.len(), catalog.len());
}

#[test]
fn the_selected_model_and_the_one_a_run_uses_are_not_removed() {
    let temp = Temp::new();
    let queue = temp.queue();
    let remove = |id: &str| {
        catalog::remove(
            &temp.cache,
            &temp.registry,
            &queue,
            &Downloads::default(),
            id,
        )
    };
    for id in ["mel-roformer-vocals", "mdx-kuielab-a-vocals"] {
        temp.put_on_disk(id, Precision::Fp16);
    }
    // No worker takes the run, so it stays on.
    select(&queue, "best");
    queue.add(vec![Source::File(temp.dir.path().join("song.wav"))]);
    let gate = CacheGate::default();
    queue.split(gate.enter(CacheUse::Split).unwrap());
    select(&queue, "fast");

    assert_eq!(
        remove("mel-roformer-vocals").unwrap_err(),
        "Best · Mel-Band Roformer is splitting songs"
    );
    assert_eq!(
        remove("mdx-kuielab-a-vocals").unwrap_err(),
        "Fast · KUIELab is the selected model"
    );
    assert!(temp.cache.models().join("mel-roformer-vocals").exists());
    assert!(temp.cache.models().join("mdx-kuielab-a-vocals").exists());

    assert!(gate.clear(|| ()).is_err());
    queue.cancel_all();
    gate.clear(|| ()).unwrap();
    remove("mel-roformer-vocals").unwrap();
    assert!(!temp.cache.models().join("mel-roformer-vocals").exists());
}

#[test]
fn a_method_setting_left_at_its_default_is_not_set() {
    let temp = Temp::new();
    let queue = temp.queue();
    let saved = |settings: SplitSettings| {
        queue.set_split_settings(settings).unwrap();
        queue.state().split
    };
    let vr = SplitSettings {
        model: "6_HP-Karaoke-UVR".to_owned(),
        window: Some(320),
        aggression: Some(5),
        stems: Some(vec!["vocals".to_owned(), "instrumental".to_owned()]),
        ..SplitSettings::default()
    };
    let unset = saved(vr.clone());
    assert_eq!(
        (unset.window, unset.aggression, unset.stems),
        (None, None, None)
    );
    let changed = SplitSettings {
        window: Some(512),
        aggression: Some(10),
        stems: Some(vec!["vocals".to_owned()]),
        ..vr
    };
    assert_eq!(saved(changed.clone()), changed);

    let mdx = SplitSettings {
        model: "fast".to_owned(),
        overlap: Some(0.25),
        ..SplitSettings::default()
    };
    assert_eq!(saved(mdx.clone()).overlap, None);
    let changed = SplitSettings {
        overlap: Some(0.5),
        ..mdx
    };
    assert_eq!(saved(changed).overlap, Some(0.5));
}

/// The dialog of `choose-model.png`: its sizes and what it shows as on disk.
#[test]
fn the_preview_catalog_has_the_shape_the_window_gets() {
    let mut catalog = Temp::new().list(Device::Cuda);
    let drawn_on_disk = [
        "mel-roformer-vocals",
        "mdx-kuielab-a-vocals",
        "6_HP-Karaoke-UVR",
        "UVR-DeNoise-Lite",
    ];
    for model in &mut catalog {
        model.on_disk = drawn_on_disk.contains(&model.id.as_str());
    }
    assert_preview("catalog.json", &catalog);
}
