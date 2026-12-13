use super::*;
use diada_core::PairKind;
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};

#[derive(Serialize, Deserialize)]
#[serde(remote = "PairKind")]
pub(super) enum Kind {
    Revolute,
    Prismatic,
    Point,
    MassCenter,
    ForcePoint,
}

pub(super) mod values {
    use super::*;
    use std::collections::BTreeMap;
    pub fn serialize<S: serde::Serializer>(
        values: &BTreeMap<Key, String>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        values.iter().collect::<Vec<_>>().serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<Key, String>, D::Error> {
        Ok(Vec::<(Key, String)>::deserialize(d)?.into_iter().collect())
    }
}

#[derive(Serialize, Deserialize)]
struct Project {
    version: u32,
    data: Draft,
}
impl Editor {
    pub fn open(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let file: Project = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Не удалось прочитать эскиз. {e}"))?;
        if file.version != 1 {
            return Err(format!("Версия эскиза {} не поддерживается.", file.version));
        }
        let d = file.data;
        let invalid_xy =
            |xy: Option<XY>| xy.is_some_and(|p| p.iter().any(|x| !x.is_finite() || x.abs() > 1e30));
        if d.pairs.iter().any(|p| {
            !matches!(p.kind, PairKind::Revolute | PairKind::Prismatic) || invalid_xy(p.xy)
        }) || d.bends.iter().any(|b| invalid_xy(b.xy))
            || d.extras
                .iter()
                .any(|p| matches!(p.kind, PairKind::Revolute | PairKind::Prismatic))
        {
            return Err("Повреждены пары или координаты эскиза.".into());
        }
        let title = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let mut editor = Self::from_draft(title, d, false);
        editor.path = Some(path.to_owned());
        Ok(editor)
    }
    pub fn save_project(&mut self, path: &Path) -> Result<(), String> {
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("diada"))
        {
            return Err("Для незавершённой схемы выберите расширение .diada.".into());
        }
        let bytes = serde_json::to_vec_pretty(&Project {
            version: 1,
            data: self.draft.clone(),
        })
        .map_err(|e| e.to_string())?;
        let tmp = path.with_extension(format!("diada.{}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        let result = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = result.and_then(|_| fs::rename(&tmp, path)) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Эскиз не сохранён. {e}"));
        }
        self.path = Some(path.to_owned());
        self.mark_saved();
        Ok(())
    }
}
