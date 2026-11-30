use rusqlite::{Connection, params};
use std::fs;
use std::path::PathBuf;
use tauri::Manager;

pub fn db_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("langchef.db"))
}

pub fn open_db(app: &tauri::AppHandle) -> Result<Connection, String> {
    let path = db_file(app)?;
    let conn = Connection::open(path).map_err(|e| e.to_string())?;
    // Breakdown sections are written by parallel requests; wait for a lock instead of failing.
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
    // WAL lets readers run during a write, and NORMAL skips an fsync per commit: sync applies one
    // transaction per change file, which was the bulk of its time.
    let _ = conn.pragma_update(None, "journal_mode", "WAL");
    let _ = conn.pragma_update(None, "synchronous", "NORMAL");
    prepare_db(&conn)?;
    Ok(conn)
}

/// Schema, migrations and bundled data. Runs on every open and must stay idempotent.
pub fn prepare_db(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS messages(
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          role TEXT NOT NULL,
          content TEXT NOT NULL,
          created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS review_items(
          id TEXT PRIMARY KEY,
          content TEXT UNIQUE NOT NULL,
          EF REAL NOT NULL,
          I INTEGER NOT NULL,
          R INTEGER NOT NULL,
          state TEXT NOT NULL DEFAULT 'new',
          step INTEGER NOT NULL DEFAULT 0,
          lapse_count INTEGER NOT NULL DEFAULT 0,
          next_review INTEGER,
          tags TEXT,
          language TEXT,
          detail TEXT,
          mnemonic TEXT,
          fsrs_stability REAL,
          fsrs_difficulty REAL
        );
        CREATE TABLE IF NOT EXISTS known_words(
          word TEXT PRIMARY KEY
        );
        CREATE TABLE IF NOT EXISTS telemetry_days(
          date TEXT PRIMARY KEY,
          sessions INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS user_activity(
          date TEXT NOT NULL,
          activity_type TEXT NOT NULL,
          count INTEGER NOT NULL DEFAULT 0,
          PRIMARY KEY (date, activity_type)
        );
        CREATE TABLE IF NOT EXISTS daily_active_time(
          date TEXT PRIMARY KEY,
          total_seconds INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS chat_sessions(
          id TEXT PRIMARY KEY,
          title TEXT,
          language TEXT,
          created_at INTEGER NOT NULL,
          last_activity INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS grammar_items(
          id TEXT PRIMARY KEY,
          pattern TEXT NOT NULL,
          detail TEXT NOT NULL DEFAULT '',
          language TEXT NOT NULL,
          level TEXT NOT NULL DEFAULT '',
          is_default INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS message_grammar_analysis(
            message_id INTEGER PRIMARY KEY,
            analysis TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS user_message_feedback(
            message_id INTEGER PRIMARY KEY,
            score INTEGER NOT NULL,
            feedback TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS study_limits(
            date TEXT NOT NULL,
            language TEXT NOT NULL DEFAULT '',
            reviews_completed INTEGER NOT NULL DEFAULT 0,
            new_cards_seen INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (date, language)
        );
        CREATE TABLE IF NOT EXISTS study(
            study_id INTEGER PRIMARY KEY AUTOINCREMENT,
            date TEXT NOT NULL,
            language TEXT NOT NULL,
            max_review INTEGER NOT NULL,
            max_new INTEGER NOT NULL,
            UNIQUE(date, language)
        );
        CREATE TABLE IF NOT EXISTS study_card(
            study_id INTEGER NOT NULL REFERENCES study(study_id),
            review_item_id TEXT NOT NULL REFERENCES review_items(id),
            kind TEXT NOT NULL,
            status TEXT NOT NULL,
            create_time INTEGER NOT NULL,
            update_time INTEGER NOT NULL,
            PRIMARY KEY (study_id, review_item_id)
        );
        CREATE INDEX IF NOT EXISTS idx_study_card_status ON study_card(study_id, status);
        CREATE TABLE IF NOT EXISTS review_answers(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            review_item_id TEXT NOT NULL,
            language TEXT,
            task TEXT NOT NULL,
            correct INTEGER NOT NULL,
            dont_know INTEGER NOT NULL DEFAULT 0,
            elapsed_ms INTEGER NOT NULL,
            hint_used INTEGER NOT NULL DEFAULT 0,
            chosen TEXT,
            chosen_item_id TEXT,
            grade TEXT NOT NULL,
            easy_allowed INTEGER NOT NULL DEFAULT 0,
            mature INTEGER NOT NULL DEFAULT 0,
            prev_state TEXT,
            overridden INTEGER NOT NULL DEFAULT 0,
            answered_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_review_answers_lang_time ON review_answers(language, answered_at);
        CREATE TABLE IF NOT EXISTS review_confusions(
            review_item_id TEXT NOT NULL,
            confused_with_id TEXT NOT NULL,
            count INTEGER NOT NULL DEFAULT 1,
            last_at INTEGER NOT NULL,
            PRIMARY KEY (review_item_id, confused_with_id)
        );
        CREATE TABLE IF NOT EXISTS confusion_diffs(
            item_a TEXT NOT NULL,
            item_b TEXT NOT NULL,
            explain_lang TEXT NOT NULL,
            kind TEXT NOT NULL,
            note TEXT NOT NULL,
            parts_a TEXT NOT NULL,
            parts_b TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            PRIMARY KEY (item_a, item_b, explain_lang)
        );
        CREATE TABLE IF NOT EXISTS app_settings(
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS translations(
            kind TEXT NOT NULL,
            ref_id INTEGER NOT NULL,
            lang TEXT NOT NULL,
            text TEXT NOT NULL,
            PRIMARY KEY (kind, ref_id, lang)
        );
        CREATE TABLE IF NOT EXISTS reading_sessions(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            language TEXT NOT NULL,
            level TEXT NOT NULL,
            title TEXT NOT NULL,
            body TEXT NOT NULL,
            plain_body TEXT NOT NULL,
            source TEXT NOT NULL,
            questions TEXT NOT NULL DEFAULT '[]',
            answers TEXT NOT NULL DEFAULT '[]',
            phase TEXT NOT NULL DEFAULT 'reading',
            current_q INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (date('now'))
        );
        CREATE TABLE IF NOT EXISTS breakdowns(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            language TEXT NOT NULL,
            explain_lang TEXT NOT NULL,
            sentence TEXT NOT NULL,
            checked INTEGER,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE (language, explain_lang, sentence)
        );
        CREATE TABLE IF NOT EXISTS breakdown_parts(
            breakdown_id INTEGER NOT NULL,
            section TEXT NOT NULL,
            data TEXT NOT NULL,
            PRIMARY KEY (breakdown_id, section)
        );
        CREATE TABLE IF NOT EXISTS jlpt_sessions(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            level TEXT NOT NULL,
            section TEXT NOT NULL,
            explain_lang TEXT NOT NULL,
            data TEXT NOT NULL,
            time_limit INTEGER NOT NULL,
            answers TEXT NOT NULL DEFAULT '[]',
            started_at INTEGER,
            finished_at INTEGER,
            finished_on TEXT,
            correct INTEGER,
            total INTEGER,
            time_used INTEGER,
            timed_out INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        "
    ).map_err(|e| e.to_string())?;
    let _ = conn.execute("ALTER TABLE messages ADD COLUMN session_id TEXT", []);
    let _ = conn.execute("ALTER TABLE chat_sessions ADD COLUMN language TEXT", []);
    let _ = conn.execute("ALTER TABLE chat_sessions ADD COLUMN selected_grammar TEXT", []);
    let _ = conn.execute("ALTER TABLE chat_sessions ADD COLUMN level TEXT", []);
    let _ = conn.execute("ALTER TABLE chat_sessions ADD COLUMN topic TEXT", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN language TEXT", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN detail TEXT", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN state TEXT DEFAULT 'new'", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN step INTEGER DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN lapse_count INTEGER DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN mnemonic TEXT", []);
    let _ = conn.execute("ALTER TABLE study_card ADD COLUMN task TEXT", []);
    // Today's queue is served in rounds: the round a card is in (NULL until first shown), and per day
    // the current round and how many fresh cards it has handed out.
    let _ = conn.execute("ALTER TABLE study_card ADD COLUMN round INTEGER", []);
    let _ = conn.execute("ALTER TABLE study ADD COLUMN round INTEGER NOT NULL DEFAULT 1", []);
    let _ = conn.execute("ALTER TABLE study ADD COLUMN round_fresh INTEGER NOT NULL DEFAULT 0", []);
    // Seconds spent on a reading article, from opening it to the last question.
    let _ = conn.execute("ALTER TABLE reading_sessions ADD COLUMN elapsed_seconds INTEGER NOT NULL DEFAULT 0", []);
    // AI-generated back of a card waiting for the user to approve it in review.
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN draft_detail TEXT", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN fsrs_stability REAL", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN fsrs_difficulty REAL", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN created_at INTEGER", []);
    let _ = conn.execute(
        "UPDATE review_items SET created_at = CAST(strftime('%s', 'now') * 1000 AS INTEGER)
         WHERE created_at IS NULL",
        [],
    );
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN mastered_at INTEGER", []);
    let _ = conn.execute(
        "UPDATE review_items SET mastered_at = CAST(strftime('%s', 'now') * 1000 AS INTEGER)
         WHERE mastered_at IS NULL AND state = 'review'",
        [],
    );
    // Language of the meaning in `detail`; a meaning in another language than the learner's counts as empty.
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN meaning_lang TEXT NOT NULL DEFAULT 'en'", []);
    // Dictionary form of a Japanese word (下がります → 下がる): one card per word, and never a wrong option for itself.
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN lemma TEXT", []);
    // Language grammar explanations are written in, and whether an AI translated them.
    let _ = conn.execute("ALTER TABLE grammar_items ADD COLUMN explain_lang TEXT NOT NULL DEFAULT 'en'", []);
    let _ = conn.execute("ALTER TABLE grammar_items ADD COLUMN ai_translated INTEGER NOT NULL DEFAULT 0", []);
    // Cached AI output is only reused while the learner reads the same language.
    let _ = conn.execute("ALTER TABLE message_grammar_analysis ADD COLUMN lang TEXT NOT NULL DEFAULT 'en'", []);
    let _ = conn.execute("ALTER TABLE user_message_feedback ADD COLUMN lang TEXT NOT NULL DEFAULT 'en'", []);
    // Grammar review: a card is a word or a grammar pattern. A grammar card points at its grammar row,
    // keeps the pattern's level, and starts with a quick level check when it is below the learner's level.
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN item_type TEXT NOT NULL DEFAULT 'word'", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN grammar_id TEXT", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN level TEXT", []);
    let _ = conn.execute("ALTER TABLE review_items ADD COLUMN placement INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_review_items_grammar ON review_items(grammar_id)", []);
    let _ = conn.execute("ALTER TABLE review_answers ADD COLUMN placement INTEGER NOT NULL DEFAULT 0", []);
    // The question's time limit and the part of it given for reading the question's text.
    let _ = conn.execute("ALTER TABLE review_answers ADD COLUMN read_ms INTEGER NOT NULL DEFAULT 0", []);
    let _ = conn.execute("ALTER TABLE review_answers ADD COLUMN time_limit_ms INTEGER NOT NULL DEFAULT 0", []);
    // When a card was last graded (seconds): FSRS needs the days since then, not since it was due.
    // Filled once from the answer log; cards without answers fall back to due date minus interval.
    if conn.execute("ALTER TABLE review_items ADD COLUMN last_review INTEGER", []).is_ok() {
        let _ = conn.execute(
            "UPDATE review_items SET last_review =
                (SELECT MAX(answered_at) / 1000 FROM review_answers a WHERE a.review_item_id = review_items.id)
             WHERE EXISTS (SELECT 1 FROM review_answers a WHERE a.review_item_id = review_items.id)",
            [],
        );
    }
    // A translated grammar row points at the row it was translated from.
    let _ = conn.execute("ALTER TABLE grammar_items ADD COLUMN source_id TEXT", []);
    let _ = conn.execute("ALTER TABLE messages ADD COLUMN parent_message_id INTEGER", []);
    let _ = conn.execute("ALTER TABLE messages ADD COLUMN is_active_path INTEGER DEFAULT 1", []);
    let _ = conn.execute("UPDATE review_items SET state = 'review' WHERE state IS NULL OR state = ''", []);
    let _ = conn.execute("UPDATE review_items SET state = 'new' WHERE state IS NULL OR state = ''", []);
    seed_bundled_grammar_if_empty(conn);
    link_bundled_translations(conn);
    migrate_sm2_to_fsrs(conn);
    migrate_telemetry_to_activity(conn)?;
    // Last: sync triggers are built from the final columns.
    crate::sync::prepare(conn)?;
    Ok(())
}

fn migrate_telemetry_to_activity(conn: &Connection) -> Result<(), String> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM user_activity",
        [],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    if count > 0 {
        return Ok(());
    }
    let telemetry_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM telemetry_days",
        [],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    if telemetry_count == 0 {
        return Ok(());
    }
    conn.execute("BEGIN TRANSACTION", []).map_err(|e| e.to_string())?;
    let result = conn.execute(
        "INSERT INTO user_activity (date, activity_type, count)
         SELECT date, 'chat', sessions FROM telemetry_days",
        [],
    );
    match result {
        Ok(_) => {
            conn.execute("COMMIT", []).map_err(|e| e.to_string())?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute("ROLLBACK", []);
            Err(e.to_string())
        }
    }
}

fn migrate_sm2_to_fsrs(conn: &Connection) {
    let migrated_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM review_items WHERE EF = -1.0",
        [],
        |row| row.get(0),
    ).unwrap_or(0);
    if migrated_count > 0 {
        return;
    }

    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM review_items WHERE EF != -1.0",
        [],
        |row| row.get(0),
    ).unwrap_or(0);
    if total == 0 {
        return;
    }

    let fsrs = match fsrs::FSRS::new(Some(&[])) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("[fsrs] Failed to create FSRS instance for migration: {}", e);
            return;
        }
    };

    let mut stmt = match conn.prepare("SELECT id, EF, I FROM review_items WHERE EF != -1.0") {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[fsrs] Failed to prepare migration query: {}", e);
            return;
        }
    };

    let rows = match stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?, row.get::<_, i64>(2)?))
    }) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[fsrs] Failed to query cards for migration: {}", e);
            return;
        }
    };

    let mut update_stmt = match conn.prepare(
        "UPDATE review_items SET EF = -1.0, fsrs_stability = ?1, fsrs_difficulty = ?2 WHERE id = ?3"
    ) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("[fsrs] Failed to prepare update statement: {}", e);
            return;
        }
    };

    let mut success = 0u32;
    let mut failures = 0u32;

    for row in rows {
        let (id, ef, interval) = match row {
            Ok(r) => r,
            Err(e) => {
                eprintln!("[fsrs] Error reading row: {}", e);
                failures += 1;
                continue;
            }
        };

        match fsrs.memory_state_from_sm2(ef as f32, interval as f32, 0.9) {
            Ok(memory_state) => {
                if let Err(e) = update_stmt.execute(params![
                    memory_state.stability,
                    memory_state.difficulty,
                    id,
                ]) {
                    eprintln!("[fsrs] Failed to update card {}: {}", id, e);
                    failures += 1;
                } else {
                    success += 1;
                }
            }
            Err(e) => {
                eprintln!("[fsrs] Failed to convert card {} (EF={}, I={}): {}", id, ef, interval, e);
                failures += 1;
            }
        }
    }

    eprintln!("[fsrs] Migration complete: {} succeeded, {} failed", success, failures);
}

/// (language, level, explanation language, content). Indonesian explanations are AI-translated.
static BUNDLED_GRAMMAR: &[(&str, &str, &str, &str)] = &[
    ("ja", "N5", "en", include_str!("../../grammar/ja/N5.md")),
    ("ja", "N4", "en", include_str!("../../grammar/ja/N4.md")),
    ("ja", "N3", "en", include_str!("../../grammar/ja/N3.md")),
    ("ja", "N2", "en", include_str!("../../grammar/ja/N2.md")),
    ("ja", "N1", "en", include_str!("../../grammar/ja/N1.md")),
    ("ja", "N5", "id", include_str!("../../grammar/ja/id/N5.md")),
    ("ja", "N4", "id", include_str!("../../grammar/ja/id/N4.md")),
    ("id", "A1", "en", include_str!("../../grammar/id/A1.md")),
    ("id", "A2", "en", include_str!("../../grammar/id/A2.md")),
];

fn parse_grammar_md(content: &str) -> Vec<(String, String)> {
    let mut items = Vec::new();
    let sections = content.split("\n---\n");

    for section in sections {
        let section = section.trim();
        if section.is_empty() {
            continue;
        }

        let mut pattern = String::new();
        let mut detail_start = 0;
        for (i, line) in section.lines().enumerate() {
            if let Some(rest) = line.strip_prefix("## ") {
                pattern = rest.trim().to_string();
                detail_start = i + 1;
                break;
            }
        }

        if pattern.is_empty() {
            continue;
        }

        let detail: String = section
            .lines()
            .skip(detail_start)
            .collect::<Vec<&str>>()
            .join("\n")
            .trim()
            .to_string();

        items.push((pattern, detail));
    }
    items
}

fn seed_bundled_grammar_if_empty(conn: &Connection) {
    for &(lang, level, explain, csv) in BUNDLED_GRAMMAR {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM grammar_items WHERE language=?1 AND level=?2 AND explain_lang=?3",
            params![lang, level, explain],
            |row| row.get(0),
        ).unwrap_or(0);

        if count > 0 {
            continue;
        }

        let items = parse_grammar_md(csv);
        eprintln!("[seed] grammar/{}/{level} ({explain}): parsed {} items", lang, items.len());
        let ai_translated = explain != "en";
        // Same id on every device, so grammar cards and edits sync (`sync::bundled_grammar_id`).
        let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for (pattern, detail) in items {
            let n = seen.entry(pattern.clone()).or_insert(0);
            let id = crate::sync::bundled_grammar_id(lang, level, explain, &pattern, *n);
            *n += 1;
            match conn.execute(
                "INSERT INTO grammar_items(id, pattern, detail, language, level, is_default, explain_lang, ai_translated)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?7)",
                params![id, pattern, detail, lang, level, explain, ai_translated],
            ) {
                Ok(_) => {}
                Err(e) => eprintln!("[seed] FAILED to insert '{}': {}", pattern, e),
            }
        }
    }
}

/// Bundled translations (e.g. `ja/id/N5.md`) list the same patterns in the same order as the English
/// files, so each translated row is paired with its original by position. Runs only while some are unpaired.
fn link_bundled_translations(conn: &Connection) {
    let groups: Vec<(String, String, String)> = conn
        .prepare(
            "SELECT DISTINCT language, level, explain_lang FROM grammar_items
             WHERE is_default = 1 AND ai_translated = 1 AND source_id IS NULL",
        )
        .and_then(|mut stmt| {
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
        })
        .unwrap_or_default();
    for (language, level, explain) in groups {
        let ids = |sql: &str, args: &[&dyn rusqlite::ToSql]| -> Vec<String> {
            conn.prepare(sql)
                .and_then(|mut stmt| stmt.query_map(args, |r| r.get(0)).map(|rows| rows.filter_map(|r| r.ok()).collect()))
                .unwrap_or_default()
        };
        let originals = ids(
            "SELECT id FROM grammar_items WHERE language = ?1 AND level = ?2 AND is_default = 1 AND ai_translated = 0 ORDER BY rowid",
            &[&language, &level],
        );
        let translated = ids(
            "SELECT id FROM grammar_items WHERE language = ?1 AND level = ?2 AND explain_lang = ?3 AND is_default = 1 AND ai_translated = 1 ORDER BY rowid",
            &[&language, &level, &explain],
        );
        if originals.len() != translated.len() {
            continue;
        }
        for (source, id) in originals.iter().zip(&translated) {
            let _ = conn.execute("UPDATE grammar_items SET source_id = ?1 WHERE id = ?2", params![source, id]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_indonesian_grammar_matches_english() {
        for &(lang, level, explain, content) in BUNDLED_GRAMMAR.iter().filter(|g| g.2 == "id") {
            let english = BUNDLED_GRAMMAR
                .iter()
                .find(|g| g.0 == lang && g.1 == level && g.2 == "en")
                .map(|g| parse_grammar_md(g.3))
                .unwrap_or_default();
            let translated = parse_grammar_md(content);
            assert_eq!(translated.len(), english.len(), "{lang}/{level} ({explain})");
            assert!(translated.iter().all(|(p, d)| !p.is_empty() && !d.is_empty()));
        }
    }
}
