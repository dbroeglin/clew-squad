use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions, ReadDir};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use ulid::Ulid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HintLevel {
    L1,
    L2,
    L3,
    L4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HintProvenance {
    Authored,
    Ai,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ProgressEvent {
    Opened,
    HintShown {
        level: HintLevel,
        provenance: HintProvenance,
    },
    Completed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Event {
    pub id: Ulid,
    #[serde(with = "event_timestamp")]
    pub timestamp: OffsetDateTime,
    pub device_id: String,
    pub exercise_id: String,
    pub event: ProgressEvent,
}

mod event_timestamp {
    use serde::{Deserialize, Deserializer, Serializer, de, ser};
    use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

    pub fn serialize<S: Serializer>(
        timestamp: &OffsetDateTime,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut value = timestamp
            .checked_to_offset(UtcOffset::UTC)
            .ok_or_else(|| ser::Error::custom("timestamp is outside the UTC range"))?
            .format(&Rfc3339)
            .map_err(ser::Error::custom)?;
        // Legacy chrono output used 0, 3, 6 or 9 fractional digits.
        if let Some(dot) = value.find('.') {
            let end = value.len() - 1; // Before the UTC suffix.
            let digits = end - dot - 1;
            let padding = (3 - digits % 3) % 3;
            value.insert_str(end, &"00"[..padding]);
        }
        serializer.serialize_str(&value)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<OffsetDateTime, D::Error> {
        let value = String::deserialize(deserializer)?;
        // The RFC 3339 parser accepts separators that the old reader rejected.
        if !matches!(value.as_bytes().get(10), Some(b'T' | b't' | b' ')) {
            return Err(de::Error::custom("invalid date/time separator"));
        }
        OffsetDateTime::parse(&value, &Rfc3339)
            .map_err(de::Error::custom)?
            .checked_to_offset(UtcOffset::UTC)
            .ok_or_else(|| de::Error::custom("timestamp is outside the UTC range"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownHint {
    pub level: HintLevel,
    pub provenance: HintProvenance,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ExerciseProgress {
    pub opened: bool,
    pub completed: bool,
    pub hints: Vec<ShownHint>,
}

/// A malformed final record was skipped. The file is not modified.
#[derive(Debug, PartialEq, Eq)]
pub struct ReplayWarning {
    pub path: PathBuf,
    pub line: usize,
}

#[derive(Debug, Default)]
pub struct EventLog {
    pub events: Vec<Event>,
    pub warnings: Vec<ReplayWarning>,
}

impl EventLog {
    pub fn progress(&self) -> BTreeMap<String, ExerciseProgress> {
        let mut progress = BTreeMap::<_, ExerciseProgress>::new();
        for event in &self.events {
            let item = progress.entry(event.exercise_id.clone()).or_default();
            match event.event {
                ProgressEvent::Opened => item.opened = true,
                ProgressEvent::HintShown { level, provenance } => {
                    item.hints.push(ShownHint { level, provenance });
                }
                ProgressEvent::Completed => item.completed = true,
            }
        }
        progress
    }
}

/// Local ADR-0012 event store. The caller supplies the profile directory and a
/// device ID that stays the same across launches.
pub struct ProgressStore {
    profile_dir: PathBuf,
    device_id: String,
}

impl ProgressStore {
    pub fn new(profile_dir: impl Into<PathBuf>, device_id: impl Into<String>) -> io::Result<Self> {
        let device_id = device_id.into();
        if device_id.is_empty()
            || !device_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "device ID must contain only ASCII letters, digits, hyphens or underscores",
            ));
        }
        Ok(Self {
            profile_dir: profile_dir.into(),
            device_id,
        })
    }

    /// Appends and flushes one event. Fails if the active file has a corrupt tail:
    /// appending would turn the tail into interior corruption.
    pub fn record(
        &self,
        exercise_id: impl Into<String>,
        event: ProgressEvent,
    ) -> io::Result<Event> {
        let now = SystemTime::now();
        let timestamp = OffsetDateTime::from(now);
        let record = Event {
            id: Ulid::from_datetime(now),
            timestamp,
            device_id: self.device_id.clone(),
            exercise_id: exercise_id.into(),
            event,
        };
        let dir = self.devices_dir().join(&self.device_id).join("events");
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!(
            "{:04}-{:02}.jsonl",
            timestamp.year(),
            u8::from(timestamp.month())
        ));
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&path)?;
        file.lock()?;
        if let Some(line) = read_events(&file, &path, drop)? {
            return Err(invalid_record(&path, line));
        }

        let mut bytes = Vec::new();
        if file.metadata()?.len() > 0 {
            file.seek(SeekFrom::End(-1))?;
            let mut last = [0];
            file.read_exact(&mut last)?;
            if last[0] != b'\n' {
                bytes.push(b'\n');
            }
        }
        serde_json::to_writer(&mut bytes, &record)?;
        bytes.push(b'\n');
        file.write_all(&bytes)?;
        file.sync_data()?;
        Ok(record)
    }

    /// Reads all device event files in timestamp, then ULID order. A malformed
    /// final record is reported in `warnings`; interior corruption is an error.
    /// This ordering is not conflict resolution.
    pub fn load(&self) -> io::Result<EventLog> {
        let mut log = EventLog::default();
        for device in read_dir_if_present(&self.devices_dir())?
            .into_iter()
            .flatten()
        {
            let device = device?;
            if !device.file_type()?.is_dir() {
                continue;
            }
            let dir = device.path().join("events");
            for entry in read_dir_if_present(&dir)?.into_iter().flatten() {
                let entry = entry?;
                let path = entry.path();
                if !is_monthly_log(&path) || !entry.file_type()?.is_file() {
                    continue;
                }
                let file = File::open(&path)?;
                file.lock_shared()?;
                if let Some(line) = read_events(&file, &path, |event| log.events.push(event))? {
                    log.warnings.push(ReplayWarning { path, line });
                }
            }
        }
        log.events.sort_by_key(|event| (event.timestamp, event.id));
        log.warnings.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(log)
    }

    fn devices_dir(&self) -> PathBuf {
        self.profile_dir.join("devices")
    }
}

fn is_monthly_log(path: &Path) -> bool {
    path.extension() == Some(OsStr::new("jsonl"))
        && path
            .file_stem()
            .and_then(OsStr::to_str)
            .is_some_and(|stem| {
                stem.split_once('-').is_some_and(|(year, month)| {
                    year.len() == 4
                        && year.bytes().all(|byte| byte.is_ascii_digit())
                        && month.len() == 2
                        && month.bytes().all(|byte| byte.is_ascii_digit())
                        && matches!(month.parse::<u8>(), Ok(1..=12))
                })
            })
}

fn read_dir_if_present(path: &Path) -> io::Result<Option<ReadDir>> {
    match fs::read_dir(path) {
        Ok(entries) => Ok(Some(entries)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn read_events(
    file: &File,
    path: &Path,
    mut collect: impl FnMut(Event),
) -> io::Result<Option<usize>> {
    let mut lines = BufReader::new(file).split(b'\n').enumerate();
    while let Some((index, bytes)) = lines.next() {
        match serde_json::from_slice(&bytes?) {
            Ok(event) => collect(event),
            Err(_) => {
                return match lines.next() {
                    None => Ok(Some(index + 1)),
                    Some((_, Err(error))) => Err(error),
                    Some((_, Ok(_))) => Err(invalid_record(path, index + 1)),
                };
            }
        }
    }
    Ok(None)
}

fn invalid_record(path: &Path, line: usize) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("invalid learner event at {}:{line}", path.display()),
    )
}
