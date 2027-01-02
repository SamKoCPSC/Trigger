use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension, params};
use trigger_core::{
    MatchEndReason, MatchResultReport, PlayerProfileStats, RecentMatchSummary,
};

use crate::traits::{
    AccountRecord, AccountStore, AssignmentState, NewAccount, PersistedAssignment,
    RecordResultOutcome, RefreshConsumeOutcome, RefreshTokenRecord, RegisteredServerRecord,
    StatsStore, StoreError,
};

/// Single-instance SQLite WAL persistence backend implementing both `AccountStore` and `StatsStore`.
pub struct SqliteStore {
    conn: Mutex<Connection>,
}

impl SqliteStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let conn = Connection::open(path).map_err(|e| StoreError::Internal(e.to_string()))?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory().map_err(|e| StoreError::Internal(e.to_string()))?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, StoreError> {
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;

            CREATE TABLE IF NOT EXISTS accounts (
                id TEXT PRIMARY KEY,
                username TEXT UNIQUE NOT NULL,
                display_name TEXT NOT NULL,
                password_hash TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS refresh_tokens (
                token_hash TEXT PRIMARY KEY,
                family_id TEXT NOT NULL,
                account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
                expires_at INTEGER NOT NULL,
                rotated_at INTEGER,
                revoked INTEGER NOT NULL DEFAULT 0
            );
            CREATE INDEX IF NOT EXISTS idx_refresh_family ON refresh_tokens(family_id);
            CREATE INDEX IF NOT EXISTS idx_refresh_account ON refresh_tokens(account_id);

            CREATE TABLE IF NOT EXISTS registered_servers (
                server_id TEXT PRIMARY KEY,
                token_hash TEXT NOT NULL,
                public_host TEXT NOT NULL DEFAULT '',
                public_port INTEGER NOT NULL DEFAULT 7777,
                registered_at INTEGER NOT NULL,
                last_seen_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS match_assignments (
                match_id TEXT PRIMARY KEY,
                server_id TEXT NOT NULL,
                map_id TEXT NOT NULL,
                mode_id INTEGER NOT NULL,
                expected_accounts_json TEXT NOT NULL,
                state TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_assignments_server_state
                ON match_assignments(server_id, state);

            CREATE TABLE IF NOT EXISTS matches (
                id TEXT PRIMARY KEY REFERENCES match_assignments(match_id),
                server_id TEXT NOT NULL,
                map_id TEXT NOT NULL,
                mode_id INTEGER NOT NULL,
                winner_account_id TEXT,
                winner_team_id INTEGER NOT NULL,
                duration_sec INTEGER NOT NULL,
                end_reason TEXT NOT NULL,
                finished_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS match_participants (
                match_id TEXT NOT NULL REFERENCES matches(id) ON DELETE CASCADE,
                account_id TEXT NOT NULL,
                display_name TEXT NOT NULL,
                is_guest INTEGER NOT NULL,
                team_id INTEGER NOT NULL,
                kills INTEGER NOT NULL,
                deaths INTEGER NOT NULL,
                score INTEGER NOT NULL,
                won INTEGER NOT NULL,
                abandoned INTEGER NOT NULL,
                PRIMARY KEY (match_id, account_id)
            );
            CREATE INDEX IF NOT EXISTS idx_participants_account
                ON match_participants(account_id);
            ",
        )
        .map_err(|e| StoreError::Internal(format!("sqlite init failed: {e}")))?;

        // Best-effort additive column migration if opening an existing pre-migration dev DB.
        let _ = conn.execute(
            "ALTER TABLE registered_servers ADD COLUMN public_host TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE registered_servers ADD COLUMN public_port INTEGER NOT NULL DEFAULT 7777",
            [],
        );

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Runs `PRAGMA wal_checkpoint(TRUNCATE)` for clean shutdown.
    pub fn checkpoint_wal(&self) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| StoreError::Internal(format!("wal checkpoint failed: {e}")))
    }
}

fn internal_err(e: impl std::fmt::Display) -> StoreError {
    StoreError::Internal(e.to_string())
}

fn row_to_account(row: &rusqlite::Row<'_>) -> rusqlite::Result<AccountRecord> {
    Ok(AccountRecord {
        id: row.get(0)?,
        username: row.get(1)?,
        display_name: row.get(2)?,
        password_hash: row.get(3)?,
        created_at: row.get::<_, i64>(4)? as u64,
    })
}

impl AccountStore for SqliteStore {
    fn create_account(&self, new: NewAccount) -> Result<AccountRecord, StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let res = conn.execute(
            "INSERT INTO accounts (id, username, display_name, password_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                new.id,
                new.username,
                new.display_name,
                new.password_hash,
                new.created_at as i64
            ],
        );
        match res {
            Ok(_) => Ok(AccountRecord {
                id: new.id,
                username: new.username,
                display_name: new.display_name,
                password_hash: new.password_hash,
                created_at: new.created_at,
            }),
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
                    || err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err(StoreError::DuplicateUsername)
            }
            Err(e) => Err(internal_err(e)),
        }
    }

    fn find_by_username(&self, username_lower: &str) -> Result<Option<AccountRecord>, StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT id, username, display_name, password_hash, created_at
             FROM accounts WHERE username = ?1",
            params![username_lower],
            row_to_account,
        )
        .optional()
        .map_err(internal_err)
    }

    fn find_by_id(&self, account_id: &str) -> Result<Option<AccountRecord>, StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT id, username, display_name, password_hash, created_at
             FROM accounts WHERE id = ?1",
            params![account_id],
            row_to_account,
        )
        .optional()
        .map_err(internal_err)
    }

    fn store_refresh_token(&self, token: RefreshTokenRecord) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO refresh_tokens (token_hash, family_id, account_id, expires_at, rotated_at, revoked)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                token.token_hash,
                token.family_id,
                token.account_id,
                token.expires_at as i64,
                token.rotated_at.map(|v| v as i64),
                i64::from(token.revoked)
            ],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn consume_refresh_token(
        &self,
        token_hash: &str,
        now_unix: u64,
    ) -> Result<RefreshConsumeOutcome, StoreError> {
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction().map_err(internal_err)?;

        let found: Option<RefreshTokenRecord> = tx
            .query_row(
                "SELECT token_hash, family_id, account_id, expires_at, rotated_at, revoked
                 FROM refresh_tokens WHERE token_hash = ?1",
                params![token_hash],
                |row| {
                    Ok(RefreshTokenRecord {
                        token_hash: row.get(0)?,
                        family_id: row.get(1)?,
                        account_id: row.get(2)?,
                        expires_at: row.get::<_, i64>(3)? as u64,
                        rotated_at: row.get::<_, Option<i64>>(4)?.map(|v| v as u64),
                        revoked: row.get::<_, i64>(5)? != 0,
                    })
                },
            )
            .optional()
            .map_err(internal_err)?;

        let Some(rec) = found else {
            return Ok(RefreshConsumeOutcome::InvalidOrExpired);
        };

        if rec.rotated_at.is_some() || rec.revoked {
            // Replay detected: revoke the entire token family immediately.
            tx.execute(
                "UPDATE refresh_tokens SET revoked = 1 WHERE family_id = ?1",
                params![rec.family_id],
            )
            .map_err(internal_err)?;
            tx.commit().map_err(internal_err)?;
            return Ok(RefreshConsumeOutcome::Reused {
                family_id: rec.family_id,
            });
        }

        if rec.expires_at <= now_unix {
            return Ok(RefreshConsumeOutcome::InvalidOrExpired);
        }

        tx.execute(
            "UPDATE refresh_tokens SET rotated_at = ?1 WHERE token_hash = ?2",
            params![now_unix as i64, token_hash],
        )
        .map_err(internal_err)?;
        tx.commit().map_err(internal_err)?;

        Ok(RefreshConsumeOutcome::Valid(rec))
    }

    fn revoke_refresh_token(&self, token_hash: &str, account_id: &str) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE refresh_tokens SET revoked = 1 WHERE token_hash = ?1 AND account_id = ?2",
            params![token_hash, account_id],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn revoke_refresh_family(&self, family_id: &str) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE refresh_tokens SET revoked = 1 WHERE family_id = ?1",
            params![family_id],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn revoke_refresh_tokens_for_account(&self, account_id: &str) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE refresh_tokens SET revoked = 1 WHERE account_id = ?1",
            params![account_id],
        )
        .map_err(internal_err)?;
        Ok(())
    }
}

impl StatsStore for SqliteStore {
    fn upsert_registered_server(&self, rec: &RegisteredServerRecord) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "INSERT INTO registered_servers (server_id, token_hash, public_host, public_port, registered_at, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(server_id) DO UPDATE SET
                 token_hash = excluded.token_hash,
                 public_host = excluded.public_host,
                 public_port = excluded.public_port,
                 registered_at = excluded.registered_at,
                 last_seen_at = excluded.last_seen_at",
            params![
                rec.server_id,
                rec.token_hash,
                rec.public_host,
                i64::from(rec.public_port),
                rec.registered_at as i64,
                rec.last_seen_at as i64
            ],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn get_registered_server(
        &self,
        server_id: &str,
    ) -> Result<Option<RegisteredServerRecord>, StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.query_row(
            "SELECT server_id, token_hash, public_host, public_port, registered_at, last_seen_at
             FROM registered_servers WHERE server_id = ?1",
            params![server_id],
            |row| {
                Ok(RegisteredServerRecord {
                    server_id: row.get(0)?,
                    token_hash: row.get(1)?,
                    public_host: row.get(2)?,
                    public_port: row.get::<_, i64>(3)?.clamp(0, 65535) as u16,
                    registered_at: row.get::<_, i64>(4)? as u64,
                    last_seen_at: row.get::<_, i64>(5)? as u64,
                })
            },
        )
        .optional()
        .map_err(internal_err)
    }

    fn touch_registered_server(&self, server_id: &str, now_unix: u64) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE registered_servers SET last_seen_at = ?1 WHERE server_id = ?2",
            params![now_unix as i64, server_id],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn delete_registered_server(&self, server_id: &str) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "DELETE FROM registered_servers WHERE server_id = ?1",
            params![server_id],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn create_match_assignment(&self, assignment: &PersistedAssignment) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let expected_json =
            serde_json::to_string(&assignment.expected_accounts).map_err(internal_err)?;
        conn.execute(
            "INSERT INTO match_assignments
             (match_id, server_id, map_id, mode_id, expected_accounts_json, state, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                assignment.match_id,
                assignment.server_id,
                assignment.map_id,
                i64::from(assignment.mode_id),
                expected_json,
                assignment.state.as_str(),
                assignment.created_at as i64,
                assignment.updated_at as i64
            ],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn update_assignment_state(
        &self,
        match_id: &str,
        state: AssignmentState,
        now_unix: u64,
    ) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE match_assignments SET state = ?1, updated_at = ?2 WHERE match_id = ?3",
            params![state.as_str(), now_unix as i64, match_id],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn transition_assignment_for_server(
        &self,
        match_id: &str,
        server_id: &str,
        state: AssignmentState,
        now_unix: u64,
    ) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        conn.execute(
            "UPDATE match_assignments SET state = ?1, updated_at = ?2
             WHERE match_id = ?3 AND server_id = ?4 AND state IN ('pending', 'reserved')",
            params![state.as_str(), now_unix as i64, match_id, server_id],
        )
        .map_err(internal_err)?;
        Ok(())
    }

    fn get_assignment(&self, match_id: &str) -> Result<Option<PersistedAssignment>, StoreError> {
        struct RawAssignmentRow {
            match_id: String,
            server_id: String,
            map_id: String,
            mode_id: i64,
            expected_json: String,
            state_str: String,
            created_at: i64,
            updated_at: i64,
        }
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let row: Option<RawAssignmentRow> = conn
            .query_row(
                "SELECT match_id, server_id, map_id, mode_id, expected_accounts_json, state, created_at, updated_at
                 FROM match_assignments WHERE match_id = ?1",
                params![match_id],
                |r| {
                    Ok(RawAssignmentRow {
                        match_id: r.get(0)?,
                        server_id: r.get(1)?,
                        map_id: r.get(2)?,
                        mode_id: r.get(3)?,
                        expected_json: r.get(4)?,
                        state_str: r.get(5)?,
                        created_at: r.get(6)?,
                        updated_at: r.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(internal_err)?;

        let Some(RawAssignmentRow {
            match_id,
            server_id,
            map_id,
            mode_id,
            expected_json,
            state_str,
            created_at,
            updated_at,
        }) = row
        else {
            return Ok(None);
        };

        let expected_accounts: Vec<String> = serde_json::from_str(&expected_json)
            .map_err(|e| StoreError::Internal(format!("corrupt expected_accounts_json: {e}")))?;
        let state = AssignmentState::from_str_opt(&state_str)
            .ok_or_else(|| StoreError::Internal(format!("unknown assignment state '{state_str}'")))?;

        Ok(Some(PersistedAssignment {
            match_id,
            server_id,
            map_id,
            mode_id: mode_id as u8,
            expected_accounts,
            state,
            created_at: created_at as u64,
            updated_at: updated_at as u64,
        }))
    }

    fn mark_stale_in_match_unreported(
        &self,
        server_id: &str,
        now_unix: u64,
    ) -> Result<Vec<String>, StoreError> {
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction().map_err(internal_err)?;
        let mut match_ids = Vec::new();
        {
            let mut stmt = tx
                .prepare(
                    "SELECT match_id FROM match_assignments WHERE server_id = ?1 AND state = 'in_match'",
                )
                .map_err(internal_err)?;
            let rows = stmt
                .query_map(params![server_id], |r| r.get::<_, String>(0))
                .map_err(internal_err)?;
            for r in rows {
                match_ids.push(r.map_err(internal_err)?);
            }
        }
        if !match_ids.is_empty() {
            tx.execute(
                "UPDATE match_assignments SET state = 'unreported', updated_at = ?1
                 WHERE server_id = ?2 AND state = 'in_match'",
                params![now_unix as i64, server_id],
            )
            .map_err(internal_err)?;
        }
        // L1: Any lingering 'reserved' assignment when server heartbeats Idle is cancelled cleanly.
        tx.execute(
            "UPDATE match_assignments SET state = 'cancelled', updated_at = ?1
             WHERE server_id = ?2 AND state = 'reserved'",
            params![now_unix as i64, server_id],
        )
        .map_err(internal_err)?;
        tx.commit().map_err(internal_err)?;
        Ok(match_ids)
    }

    fn record_match_result(
        &self,
        report: &MatchResultReport,
        now_unix: u64,
    ) -> Result<RecordResultOutcome, StoreError> {
        let mut conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let tx = conn.transaction().map_err(internal_err)?;

        let assignment_row: Option<(String, String, String)> = tx
            .query_row(
                "SELECT server_id, expected_accounts_json, state
                 FROM match_assignments WHERE match_id = ?1",
                params![report.match_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(internal_err)?;

        let Some((assigned_server_id, expected_json, state_str)) = assignment_row else {
            return Err(StoreError::NotFound(format!(
                "match_id '{}' was not issued by this control plane",
                report.match_id
            )));
        };

        if assigned_server_id != report.server_id {
            return Err(StoreError::Forbidden(format!(
                "match_id '{}' is assigned to server '{}', not '{}'",
                report.match_id, assigned_server_id, report.server_id
            )));
        }

        match AssignmentState::from_str_opt(&state_str) {
            Some(AssignmentState::Finalized) => {
                return Ok(RecordResultOutcome::AlreadyRecorded);
            }
            Some(AssignmentState::Cancelled | AssignmentState::Unreported) => {
                return Err(StoreError::Conflict(format!(
                    "match_id '{}' is already closed ({state_str})",
                    report.match_id
                )));
            }
            Some(
                AssignmentState::Pending | AssignmentState::Reserved | AssignmentState::InMatch,
            ) => {}
            None => {
                return Err(StoreError::Internal(format!(
                    "corrupt assignment state '{state_str}'"
                )));
            }
        }

        let expected_accounts: Vec<String> =
            serde_json::from_str(&expected_json).map_err(internal_err)?;
        let mut seen_participants = HashSet::with_capacity(report.participants.len());
        for p in &report.participants {
            if !expected_accounts.iter().any(|id| id == &p.account_id) {
                return Err(StoreError::InvalidInput(format!(
                    "participant account_id '{}' was not assigned to match '{}'",
                    p.account_id, report.match_id
                )));
            }
            if !seen_participants.insert(p.account_id.as_str()) {
                return Err(StoreError::InvalidInput(format!(
                    "duplicate participant account_id '{}' in match '{}'",
                    p.account_id, report.match_id
                )));
            }
        }

        // Anti-farming rule (N4): Forfeit outcomes record abandon/loss for leavers only and award
        // no standard win to remaining players.
        let is_forfeit = report.end_reason == MatchEndReason::Forfeit;
        let winner_account_id = if is_forfeit {
            None
        } else {
            report.winner_account_id.as_deref()
        };
        let winner_team_id = if is_forfeit { 0 } else { report.winner_team_id };

        tx.execute(
            "INSERT INTO matches
             (id, server_id, map_id, mode_id, winner_account_id, winner_team_id, duration_sec, end_reason, finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                report.match_id,
                report.server_id,
                report.map_id,
                i64::from(report.mode_id),
                winner_account_id,
                i64::from(winner_team_id),
                i64::from(report.duration_sec),
                report.end_reason.as_str(),
                now_unix as i64
            ],
        )
        .map_err(internal_err)?;

        for p in &report.participants {
            let effective_won = if is_forfeit { false } else { p.won };
            tx.execute(
                "INSERT INTO match_participants
                 (match_id, account_id, display_name, is_guest, team_id, kills, deaths, score, won, abandoned)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    report.match_id,
                    p.account_id,
                    p.display_name,
                    i64::from(p.is_guest),
                    i64::from(p.team_id),
                    i64::from(p.kills),
                    i64::from(p.deaths),
                    i64::from(p.score),
                    i64::from(effective_won),
                    i64::from(p.abandoned),
                ],
            )
            .map_err(internal_err)?;
        }

        tx.execute(
            "UPDATE match_assignments SET state = 'finalized', updated_at = ?1 WHERE match_id = ?2",
            params![now_unix as i64, report.match_id],
        )
        .map_err(internal_err)?;

        tx.commit().map_err(internal_err)?;
        Ok(RecordResultOutcome::Recorded)
    }

    fn get_profile_stats(
        &self,
        account_id: &str,
        recent_limit: usize,
    ) -> Result<Option<PlayerProfileStats>, StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        let account: Option<(String, String, String)> = conn
            .query_row(
                "SELECT id, username, display_name FROM accounts WHERE id = ?1",
                params![account_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(internal_err)?;

        let Some((id, username, display_name)) = account else {
            return Ok(None);
        };

        let (wins, losses, abandons, kills, deaths, matches_played): (
            i64,
            i64,
            i64,
            i64,
            i64,
            i64,
        ) = conn
            .query_row(
                "SELECT
                    COALESCE(SUM(CASE WHEN mp.won = 1 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE
                        WHEN mp.abandoned = 1 THEN 1
                        WHEN mp.won = 0 AND m.end_reason != 'forfeit'
                             AND (m.winner_account_id IS NOT NULL OR m.winner_team_id != 0) THEN 1
                        ELSE 0
                    END), 0),
                    COALESCE(SUM(CASE WHEN mp.abandoned = 1 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(mp.kills), 0),
                    COALESCE(SUM(mp.deaths), 0),
                    COUNT(*)
                 FROM match_participants mp
                 JOIN matches m ON m.id = mp.match_id
                 WHERE mp.account_id = ?1",
                params![account_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .map_err(internal_err)?;

        let mut recent_matches = Vec::new();
        let mut stmt = conn
            .prepare(
                "SELECT m.id, m.map_id, m.mode_id, mp.kills, mp.deaths, mp.score,
                        mp.won, mp.abandoned, m.end_reason, m.finished_at
                 FROM match_participants mp
                 JOIN matches m ON m.id = mp.match_id
                 WHERE mp.account_id = ?1
                 ORDER BY m.finished_at DESC
                 LIMIT ?2",
            )
            .map_err(internal_err)?;
        let rows = stmt
            .query_map(params![account_id, recent_limit as i64], |r| {
                let reason_str: String = r.get(8)?;
                Ok(RecentMatchSummary {
                    match_id: r.get(0)?,
                    map_id: r.get(1)?,
                    mode_id: r.get::<_, i64>(2)? as u8,
                    kills: r.get::<_, i64>(3)? as u16,
                    deaths: r.get::<_, i64>(4)? as u16,
                    score: r.get::<_, i64>(5)? as i32,
                    won: r.get::<_, i64>(6)? != 0,
                    abandoned: r.get::<_, i64>(7)? != 0,
                    end_reason: MatchEndReason::from_str_opt(&reason_str)
                        .unwrap_or(MatchEndReason::ScoreLimit),
                    finished_at_unix: r.get::<_, i64>(9)? as u64,
                })
            })
            .map_err(internal_err)?;
        for row in rows {
            recent_matches.push(row.map_err(internal_err)?);
        }

        Ok(Some(PlayerProfileStats {
            account_id: id,
            username,
            display_name,
            is_guest: false,
            wins: wins.max(0) as u32,
            losses: losses.max(0) as u32,
            abandons: abandons.max(0) as u32,
            kills: kills.max(0) as u32,
            deaths: deaths.max(0) as u32,
            matches_played: matches_played.max(0) as u32,
            recent_matches,
        }))
    }

    fn ping(&self) -> Result<(), StoreError> {
        let conn = self.conn.lock().unwrap_or_else(|e| e.into_inner());
        // M4: Probe write-lockability of the main SQLite database file (not TEMP RAM DB).
        conn.execute_batch("BEGIN IMMEDIATE; ROLLBACK;")
            .map_err(internal_err)
    }
}
