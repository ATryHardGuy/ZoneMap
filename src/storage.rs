use crate::model::{RoomZone, SignalGrade};
use rusqlite::{params, Connection, OptionalExtension};
use std::env;
use std::fs;
use std::path::PathBuf;

pub fn db_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("ZoneMap")
                .join("zonemap.db");
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(xdg_data) = env::var_os("XDG_DATA_HOME") {
            if !xdg_data.is_empty() {
                return PathBuf::from(xdg_data).join("zonemap").join("zonemap.db");
            }
        }
        if let Some(home) = env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("zonemap")
                .join("zonemap.db");
        }
    }

    PathBuf::from("zonemap.db")
}

fn open_db() -> Result<Connection, String> {
    let path = db_path();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("create data dir failed: {e}"))?;
        }
    }

    let conn = Connection::open(&path).map_err(|e| format!("open sqlite failed: {e}"))?;
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS room_zones (
            sort_order INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            x REAL NOT NULL,
            y REAL NOT NULL,
            w REAL NOT NULL,
            h REAL NOT NULL,
            sample_count INTEGER NOT NULL,
            avg_rssi_dbm INTEGER,
            min_rssi_dbm INTEGER,
            max_rssi_dbm INTEGER,
            avg_rtt_ms REAL,
            poor_samples INTEGER NOT NULL,
            last_grade TEXT
        );
        ",
    )
    .map_err(|e| format!("init schema failed: {e}"))?;

    Ok(conn)
}

fn encode_grade(grade: Option<SignalGrade>) -> Option<&'static str> {
    match grade {
        Some(SignalGrade::Good) => Some("good"),
        Some(SignalGrade::Fair) => Some("fair"),
        Some(SignalGrade::Poor) => Some("poor"),
        None => None,
    }
}

fn decode_grade(raw: Option<String>) -> Option<SignalGrade> {
    match raw.as_deref() {
        Some("good") => Some(SignalGrade::Good),
        Some("fair") => Some(SignalGrade::Fair),
        Some("poor") => Some(SignalGrade::Poor),
        _ => None,
    }
}

pub fn load_rooms() -> Result<Option<Vec<RoomZone>>, String> {
    let conn = open_db()?;
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM room_zones", [], |r| r.get(0))
        .optional()
        .map_err(|e| format!("count rooms failed: {e}"))?
        .unwrap_or(0);

    if count == 0 {
        return Ok(None);
    }

    let mut stmt = conn
        .prepare(
            "
            SELECT
                name, x, y, w, h,
                sample_count, avg_rssi_dbm, min_rssi_dbm, max_rssi_dbm,
                avg_rtt_ms, poor_samples, last_grade
            FROM room_zones
            ORDER BY sort_order ASC
            ",
        )
        .map_err(|e| format!("prepare load rooms failed: {e}"))?;

    let rows = stmt
        .query_map([], |row| {
            let grade_str: Option<String> = row.get(11)?;
            let sample_count_u: u32 = row.get::<_, i64>(5)?.max(0) as u32;
            let poor_samples_u: u32 = row.get::<_, i64>(10)?.max(0) as u32;
            Ok(RoomZone {
                name: row.get(0)?,
                x: row.get(1)?,
                y: row.get(2)?,
                w: row.get(3)?,
                h: row.get(4)?,
                sample_count: sample_count_u,
                avg_rssi_dbm: row.get(6)?,
                min_rssi_dbm: row.get(7)?,
                max_rssi_dbm: row.get(8)?,
                avg_rtt_ms: row.get(9)?,
                poor_samples: poor_samples_u,
                last_grade: decode_grade(grade_str),
            })
        })
        .map_err(|e| format!("query rooms failed: {e}"))?;

    let mut rooms = Vec::new();
    for item in rows {
        rooms.push(item.map_err(|e| format!("read room row failed: {e}"))?);
    }
    Ok(Some(rooms))
}

pub fn save_rooms(rooms: &[RoomZone]) -> Result<(), String> {
    let mut conn = open_db()?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("begin tx failed: {e}"))?;

    tx.execute("DELETE FROM room_zones", [])
        .map_err(|e| format!("clear room_zones failed: {e}"))?;

    {
        let mut stmt = tx
            .prepare(
                "
                INSERT INTO room_zones (
                    sort_order, name, x, y, w, h,
                    sample_count, avg_rssi_dbm, min_rssi_dbm, max_rssi_dbm,
                    avg_rtt_ms, poor_samples, last_grade
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                ",
            )
            .map_err(|e| format!("prepare insert failed: {e}"))?;

        for (idx, room) in rooms.iter().enumerate() {
            stmt.execute(params![
                idx as i64,
                room.name,
                room.x,
                room.y,
                room.w,
                room.h,
                room.sample_count as i64,
                room.avg_rssi_dbm,
                room.min_rssi_dbm,
                room.max_rssi_dbm,
                room.avg_rtt_ms,
                room.poor_samples as i64,
                encode_grade(room.last_grade),
            ])
            .map_err(|e| format!("insert room failed: {e}"))?;
        }
    }

    tx.commit().map_err(|e| format!("commit tx failed: {e}"))?;
    Ok(())
}