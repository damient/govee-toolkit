//! The groups of a backup. The user chooses them at export, and an import
//! writes the groups that the document lists and keeps the others.

use serde::{Deserialize, Serialize};

use crate::server::ServerSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Content {
    /// `config.yaml`, the API key, the rooms and the transition.
    Devices,
    /// The presets, the Home scenes, and `tracks` and `scenes` of the work
    /// folder.
    Library,
    /// `DreamView`.
    Live,
    /// The 3D layouts, the pads, and `effects` of the work folder.
    Stage,
    /// The programs and the switch.
    Autopilot,
    Remote,
    /// `studio.json`, and the other keys of `server.json` except the work
    /// folder.
    Settings,
}

/// The groups of a document from a server that wrote no list.
pub(crate) const ALL: [Content; 7] = [
    Content::Devices,
    Content::Library,
    Content::Live,
    Content::Stage,
    Content::Autopilot,
    Content::Remote,
    Content::Settings,
];

/// The folders of the work folder, with their group.
const FOLDERS: [(&str, Content); 3] = [
    ("tracks", Content::Library),
    ("scenes", Content::Library),
    ("effects", Content::Stage),
];

/// The folders of the work folder that `content` carries.
pub(crate) fn folders(content: &[Content]) -> Vec<&'static str> {
    FOLDERS
        .iter()
        .filter(|(_, group)| content.contains(group))
        .map(|(folder, _)| *folder)
        .collect()
}

/// `devices,library`. `None` gives [`ALL`]. Errors on an unknown or empty list.
pub(crate) fn parse(list: Option<&str>) -> Result<Vec<Content>, String> {
    let Some(list) = list else {
        return Ok(ALL.to_vec());
    };
    let mut chosen = Vec::new();
    for name in list.split(',').filter(|name| !name.is_empty()) {
        let one = serde_json::from_value(serde_json::Value::String(name.to_owned()))
            .map_err(|_| format!("`{name}` is not a part of a backup"))?;
        if !chosen.contains(&one) {
            chosen.push(one);
        }
    }
    if chosen.is_empty() {
        return Err("choose what to export".to_owned());
    }
    Ok(chosen)
}

/// Copies the keys of `content` from `from`. The work folder stays.
pub(crate) fn merge(into: &mut ServerSettings, from: ServerSettings, content: &[Content]) {
    // No `..`: a new key of `server.json` must pick its group here.
    let ServerSettings {
        share,
        work_folder: _,
        wifi,
        catalog_updates,
        remote,
        transition_ms,
        autopilot,
        stats,
        access,
    } = from;
    if content.contains(&Content::Settings) {
        into.share = share;
        into.catalog_updates = catalog_updates;
        into.stats = stats;
        into.access = access;
        into.wifi = wifi;
    }
    if content.contains(&Content::Devices) {
        into.transition_ms = transition_ms;
    }
    if content.contains(&Content::Autopilot) {
        into.autopilot = autopilot;
    }
    if content.contains(&Content::Remote) {
        into.remote = remote;
    }
}

/// The keys of `content`, and the defaults for the others.
pub(crate) fn only(settings: &ServerSettings, content: &[Content]) -> ServerSettings {
    let mut out = ServerSettings::default();
    merge(&mut out, settings.clone(), content);
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::server::Wifi;

    #[test]
    fn a_list_names_the_groups() {
        assert_eq!(parse(None).unwrap(), ALL);
        assert_eq!(
            parse(Some("stage,live,stage")).unwrap(),
            [Content::Stage, Content::Live]
        );
        assert!(parse(Some("")).is_err());
        assert!(parse(Some("live,lamps")).is_err());
        assert_eq!(folders(&[Content::Stage]), ["effects"]);
    }

    #[test]
    fn a_merge_keeps_the_groups_out_of_the_list() {
        let mut here = ServerSettings {
            transition_ms: 300,
            ..ServerSettings::default()
        };
        let other = ServerSettings {
            wifi: Some(Wifi {
                network: "home".to_owned(),
                password: "secret".to_owned(),
            }),
            work_folder: Some("/elsewhere".into()),
            ..ServerSettings::default()
        };
        merge(&mut here, other, &[Content::Remote]);
        assert!(here.wifi.is_none());
        assert_eq!(here.transition_ms, 300);
        assert!(here.work_folder.is_none());
    }
}
