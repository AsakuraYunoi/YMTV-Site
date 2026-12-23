use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

use rusqlite::{params, params_from_iter, types::Value, Connection, OpenFlags, OptionalExtension};

use crate::{
    auth::AuthUser,
    error::ApiError,
    models::{
        member_from_row, ActivityDto, ActivityRow, BootstrapDto, CarouselSlideDto, CommentRow,
        CrewDto, CrewRow, EquipmentBrand, ForumBoardDef, GearLoanDto, GearLoanRow, MemberDto,
        MemberRow, NoteCommentDto, NoteDetailDto, NoteFullRow, NoteSummaryDto, NoteSummaryRow,
        NotesQuery, NotificationDto, NotificationRow, PaginatedNotesDto, ParticipantRow,
        PublicMemberProfileDto, RegistrationSettingsDto, SiteConfigDto, StationGearDto,
        StationGearRow, StorageCardDto, StorageCardRow, YunoPassConfigDto,
    },
    seed,
};

/// 线程安全的 SQLite 连接包装（替代 sqlx::SqlitePool）
#[derive(Clone)]
pub struct SqliteDb {
    conn: Arc<Mutex<Connection>>,
}

impl SqliteDb {
    pub fn new(conn: Connection) -> Self {
        Self {
            conn: Arc::new(Mutex::new(conn)),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }
}

pub fn is_staff_viewer(auth: Option<&AuthUser>) -> bool {
    matches!(auth.map(|u| u.role.as_str()), Some("member" | "super_admin"))
}

pub fn display_name_for_viewer(name: &str, nickname: &str, is_staff: bool, is_self: bool) -> String {
    if is_staff || is_self {
        name.to_string()
    } else if !nickname.trim().is_empty() {
        nickname.trim().to_string()
    } else {
        name.to_string()
    }
}

pub struct DbPools {
    pub write: SqliteDb,
    pub read: SqliteDb,
}

pub fn connect(database_path: &Path) -> anyhow::Result<DbPools> {
    if let Some(parent) = database_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    let write_conn = Connection::open(database_path)?;
    write_conn.busy_timeout(Duration::from_secs(5))?;
    write_conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA wal_autocheckpoint = 100;
         PRAGMA journal_size_limit = 1048576;",
    )?;
    write_conn.execute_batch(include_str!("schema.sql"))?;

    let read_conn = Connection::open_with_flags(
        database_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    read_conn.busy_timeout(Duration::from_secs(5))?;
    read_conn.execute_batch("PRAGMA foreign_keys = ON;")?;

    Ok(DbPools {
        write: SqliteDb::new(write_conn),
        read: SqliteDb::new(read_conn),
    })
}

fn user_note_flags(
    pool: &SqliteDb,
    member_id: Option<&str>,
) -> Result<(HashSet<String>, HashSet<String>), ApiError> {
    let Some(uid) = member_id else {
        return Ok((HashSet::new(), HashSet::new()));
    };
    let conn = pool.lock();
    let mut liked_stmt = conn.prepare("SELECT note_id FROM note_likes WHERE member_id = ?")?;
    let liked = liked_stmt
        .query_map(params![uid], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<HashSet<String>>>()?;
    let mut bm_stmt = conn.prepare("SELECT note_id FROM note_bookmarks WHERE member_id = ?")?;
    let bookmarked = bm_stmt
        .query_map(params![uid], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<HashSet<String>>>()?;
    Ok((liked, bookmarked))
}

fn parse_note_media_urls(raw: &str, media_type: &str, media_url: &str) -> Vec<String> {
    let mut urls: Vec<String> = serde_json::from_str::<Vec<String>>(raw)
        .unwrap_or_default()
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if urls.is_empty() && media_type == "image" && !media_url.trim().is_empty() {
        urls.push(media_url.trim().to_string());
    }
    urls
}

fn map_note_summary(
    row: NoteSummaryRow,
    liked: &HashSet<String>,
    bookmarked: &HashSet<String>,
) -> NoteSummaryDto {
    let liked_by_current_user = liked.contains(&row.id);
    let bookmarked_by_current_user = bookmarked.contains(&row.id);
    let media_urls = parse_note_media_urls(&row.media_urls, &row.media_type, &row.media_url);
    NoteSummaryDto {
        id: row.id,
        title: row.title,
        excerpt: row.excerpt,
        board: row.board,
        category: row.category,
        media_type: row.media_type,
        media_src: row.media_url,
        media_urls,
        poster: row.poster_url,
        author_id: row.author_id,
        published_at: row.published_at,
        last_reply_at: row.last_reply_at,
        is_pinned: row.is_pinned != 0,
        is_featured: row.is_featured != 0,
        is_locked: row.is_locked != 0,
        is_public: row.is_public != 0,
        view_count: row.view_count,
        activity_id: row.activity_id,
        external_video_url: row.external_video_url,
        like_count: row.like_count,
        comment_count: row.comment_count,
        liked_by_current_user,
        bookmarked_by_current_user,
    }
}

pub fn load_notifications(
    pool: &SqliteDb,
    member_id: &str,
) -> Result<Vec<NotificationDto>, ApiError> {
    let conn = pool.lock();
    let mut stmt = conn.prepare(
        "SELECT n.id, n.recipient_id, n.actor_id, n.type, n.note_id,
                nt.title AS note_title, nt.poster_url AS note_poster,
                n.comment_id, nc.content AS comment_content, nc.image_url AS comment_image,
                n.activity_id, a.name AS activity_name,
                n.gear_loan_id, sg.name AS gear_name, gl.due_date AS loan_due_date,
                gl.purpose AS loan_purpose, gl.status AS loan_status,
                n.is_read, n.created_at
         FROM notifications n
         LEFT JOIN notes nt ON nt.id = n.note_id
         LEFT JOIN note_comments nc ON nc.id = n.comment_id
         LEFT JOIN activities a ON a.id = n.activity_id
         LEFT JOIN gear_loans gl ON gl.id = n.gear_loan_id
         LEFT JOIN station_gear sg ON sg.id = gl.gear_id
         WHERE n.recipient_id = ?
         ORDER BY n.created_at DESC
         LIMIT 100",
    )?;
    let rows = stmt
        .query_map(params![member_id], NotificationRow::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(rows
        .into_iter()
        .map(|row| NotificationDto {
            id: row.id,
            recipient_id: row.recipient_id,
            actor_id: row.actor_id,
            kind: row.kind,
            created_at: row.created_at,
            read: row.is_read != 0,
            note_id: row.note_id,
            note_title: row.note_title,
            note_poster: row.note_poster,
            comment_id: row.comment_id,
            comment_content: row.comment_content,
            comment_image: row.comment_image,
            activity_id: row.activity_id,
            activity_name: row.activity_name,
            gear_loan_id: row.gear_loan_id,
            gear_name: row.gear_name,
            loan_due_date: row.loan_due_date,
            loan_purpose: row.loan_purpose,
            loan_status: row.loan_status,
        })
        .collect())
}

pub fn load_notes_page(
    pool: &SqliteDb,
    auth: Option<&AuthUser>,
    query: &NotesQuery,
) -> Result<PaginatedNotesDto, ApiError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(12).clamp(1, 50);
    let offset = (page - 1) * page_size;
    let current_uid = auth.map(|u| u.member_id.as_str());

    let mut where_sql = String::from(" WHERE 1=1");
    let mut bind_values: Vec<Value> = Vec::new();

    if !is_staff_viewer(auth) {
        where_sql.push_str(" AND n.is_public = 1");
    }

    if let Some(board) = query
        .board
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "全部")
    {
        where_sql.push_str(" AND n.board = ?");
        bind_values.push(Value::Text(board.to_string()));
    }
    if let Some(cat) = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "全部")
    {
        where_sql.push_str(" AND n.category = ?");
        bind_values.push(Value::Text(cat.to_string()));
    }
    if let Some(author_id) = query
        .author_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        where_sql.push_str(" AND n.author_id = ?");
        bind_values.push(Value::Text(author_id.to_string()));
    }
    if let Some(activity_id) = query
        .activity_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        where_sql.push_str(" AND n.activity_id = ?");
        bind_values.push(Value::Text(activity_id.to_string()));
    }
    if query.bookmarked == Some(true) {
        if let Some(uid) = current_uid {
            where_sql.push_str(
                " AND EXISTS (SELECT 1 FROM note_bookmarks nb WHERE nb.note_id = n.id AND nb.member_id = ?)",
            );
            bind_values.push(Value::Text(uid.to_string()));
        } else {
            where_sql.push_str(" AND 1=0");
        }
    }
    if let Some(q) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if q.chars().count() >= 3 {
            let escaped = format!("\"{}\"", q.replace('"', "\"\""));
            where_sql.push_str(
                " AND n.id IN (SELECT note_id FROM notes_fts WHERE notes_fts MATCH ?)",
            );
            bind_values.push(Value::Text(escaped));
        } else {
            let pattern = format!("%{q}%");
            let name_col = if is_staff_viewer(auth) {
                "m.name"
            } else {
                "COALESCE(NULLIF(m.nickname, ''), m.name)"
            };
            where_sql.push_str(&format!(
                " AND (n.title LIKE ? OR n.content LIKE ? OR {name_col} LIKE ?)"
            ));
            bind_values.push(Value::Text(pattern.clone()));
            bind_values.push(Value::Text(pattern.clone()));
            bind_values.push(Value::Text(pattern));
        }
    }

    let order_clause = if query
        .author_id
        .as_deref()
        .map(str::trim)
        .is_some_and(|v| !v.is_empty())
    {
        match query.sort.as_deref().unwrap_or("newest") {
            "most_liked" => " ORDER BY n.is_pinned DESC, like_count DESC, n.published_at DESC",
            "most_commented" => " ORDER BY n.is_pinned DESC, comment_count DESC, n.last_reply_at DESC",
            _ => " ORDER BY n.is_pinned DESC, n.published_at DESC",
        }
    } else {
        match query.sort.as_deref().unwrap_or("newest") {
            "latest_reply" => " ORDER BY n.last_reply_at DESC, n.published_at DESC",
            "most_liked" => " ORDER BY like_count DESC, n.published_at DESC",
            "most_commented" => " ORDER BY comment_count DESC, n.last_reply_at DESC",
            _ => " ORDER BY n.published_at DESC",
        }
    };

    let count_sql = format!(
        "SELECT COUNT(*) FROM notes n LEFT JOIN members m ON m.id = n.author_id{where_sql}"
    );
    let data_sql = format!(
        "SELECT n.id, n.title, n.excerpt, n.board, n.category, n.media_type, n.media_url, n.media_urls, n.poster_url,
                n.author_id, n.published_at, n.last_reply_at, n.is_pinned, n.is_featured, n.is_locked, n.is_public,
                n.view_count, n.activity_id, n.external_video_url,
                (SELECT COUNT(*) FROM note_likes nl WHERE nl.note_id = n.id) AS like_count,
                (SELECT COUNT(*) FROM note_comments nc WHERE nc.note_id = n.id) AS comment_count
         FROM notes n
         LEFT JOIN members m ON m.id = n.author_id{where_sql}{order_clause} LIMIT ? OFFSET ?"
    );

    let (total, rows) = {
        let conn = pool.lock();
        let total: i64 =
            conn.query_row(&count_sql, params_from_iter(bind_values.iter()), |row| {
                row.get(0)
            })?;
        let mut data_values = bind_values;
        data_values.push(Value::Integer(page_size));
        data_values.push(Value::Integer(offset));
        let mut stmt = conn.prepare(&data_sql)?;
        let rows = stmt
            .query_map(params_from_iter(data_values.iter()), NoteSummaryRow::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        (total, rows)
    };

    let (liked, bookmarked) = user_note_flags(pool, current_uid)?;
    let items = rows
        .into_iter()
        .map(|row| map_note_summary(row, &liked, &bookmarked))
        .collect();

    Ok(PaginatedNotesDto {
        items,
        total,
        page,
        page_size,
    })
}

pub fn load_note_detail(
    pool: &SqliteDb,
    auth: Option<&AuthUser>,
    note_id: &str,
    increment_view: bool,
) -> Result<Option<NoteDetailDto>, ApiError> {
    let conn = pool.lock();
    if increment_view {
        conn.execute(
            "UPDATE notes SET view_count = view_count + 1 WHERE id = ?",
            params![note_id],
        )?;
    }
    let row: Option<NoteFullRow> = conn
        .query_row(
            "SELECT id, title, excerpt, content, board, category, media_type, media_url, media_urls, poster_url,
                    author_id, published_at, last_reply_at, is_pinned, is_featured, is_locked, is_public,
                    view_count, activity_id, external_video_url
             FROM notes
             WHERE id = ?",
            params![note_id],
            NoteFullRow::from_row,
        )
        .optional()?;
    let Some(row) = row else {
        return Ok(None);
    };
    if row.is_public == 0 && !is_staff_viewer(auth) {
        return Ok(None);
    }

    let current_uid = auth.map(|u| u.member_id.as_str());
    let mut liked_stmt = conn.prepare("SELECT member_id FROM note_likes WHERE note_id = ?")?;
    let liked_by_ids = liked_stmt
        .query_map(params![note_id], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let liked_by_current_user = current_uid
        .map(|uid| liked_by_ids.iter().any(|id| id == uid))
        .unwrap_or(false);

    let bookmarked_by_current_user = if let Some(uid) = current_uid {
        conn.query_row(
            "SELECT 1 FROM note_bookmarks WHERE note_id = ? AND member_id = ?",
            params![note_id, uid],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .is_some()
    } else {
        false
    };

    let subscribed_by_current_user = if let Some(uid) = current_uid {
        conn.query_row(
            "SELECT 1 FROM note_subscriptions WHERE note_id = ? AND member_id = ?",
            params![note_id, uid],
            |r| r.get::<_, i64>(0),
        )
        .optional()?
        .is_some()
    } else {
        false
    };

    // 未登录访客默认不返回评论内容，注册/登录后（含游客与台员）方可查看评论
    let (comment_count, comments): (i64, Vec<NoteCommentDto>) = if auth.is_some() {
        let mut comment_stmt = conn.prepare(
            "SELECT id, note_id, author_id, content, image_url, reply_to_id, created_at
             FROM note_comments
             WHERE note_id = ?
             ORDER BY created_at ASC",
        )?;
        let comment_rows = comment_stmt
            .query_map(params![note_id], CommentRow::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut cl_stmt = conn.prepare(
            "SELECT cl.comment_id, cl.member_id
             FROM note_comment_likes cl
             JOIN note_comments nc ON nc.id = cl.comment_id
             WHERE nc.note_id = ?",
        )?;
        let comment_like_rows = cl_stmt
            .query_map(params![note_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut comment_like_counts: HashMap<String, i64> = HashMap::new();
        let mut current_liked_comments: HashSet<String> = HashSet::new();
        for (cid, mid) in comment_like_rows {
            *comment_like_counts.entry(cid.clone()).or_insert(0) += 1;
            if current_uid == Some(mid.as_str()) {
                current_liked_comments.insert(cid);
            }
        }

        let list: Vec<NoteCommentDto> = comment_rows
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let like_count = *comment_like_counts.get(&item.id).unwrap_or(&0);
                let liked = current_liked_comments.contains(&item.id);
                NoteCommentDto {
                    id: item.id,
                    author_id: item.author_id,
                    content: item.content,
                    image_url: item.image_url,
                    created_at: item.created_at,
                    reply_to_id: item.reply_to_id,
                    like_count,
                    liked_by_current_user: liked,
                    floor: (index + 1) as i64,
                }
            })
            .collect();
        let count = list.len() as i64;
        (count, list)
    } else {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM note_comments WHERE note_id = ?",
            params![note_id],
            |r| r.get(0),
        )?;
        (count, Vec::new())
    };

    let like_count = liked_by_ids.len() as i64;
    let media_urls = parse_note_media_urls(&row.media_urls, &row.media_type, &row.media_url);

    Ok(Some(NoteDetailDto {
        id: row.id,
        title: row.title,
        excerpt: row.excerpt,
        content: row.content,
        board: row.board,
        category: row.category,
        media_type: row.media_type,
        media_src: row.media_url,
        media_urls,
        poster: row.poster_url,
        author_id: row.author_id,
        published_at: row.published_at,
        last_reply_at: row.last_reply_at,
        is_pinned: row.is_pinned != 0,
        is_featured: row.is_featured != 0,
        is_locked: row.is_locked != 0,
        is_public: row.is_public != 0,
        view_count: row.view_count,
        activity_id: row.activity_id,
        external_video_url: row.external_video_url,
        liked_by_ids,
        like_count,
        comment_count,
        liked_by_current_user,
        bookmarked_by_current_user,
        subscribed_by_current_user,
        comments,
    }))
}

pub fn load_activities(pool: &SqliteDb) -> Result<Vec<ActivityDto>, ApiError> {
    let conn = pool.lock();
    let mut act_stmt = conn.prepare(
        "SELECT id, name, date, location, copy_status, copy_status_updated_by, copy_status_updated_at,
                created_by, history_card_count, created_at
         FROM activities
         ORDER BY created_at DESC",
    )?;
    let activity_rows = act_stmt
        .query_map([], ActivityRow::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut crew_stmt =
        conn.prepare("SELECT activity_id, member_id, role, copy_status FROM activity_crew")?;
    let crew_rows = crew_stmt
        .query_map([], CrewRow::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut part_stmt =
        conn.prepare("SELECT activity_id, member_id, copy_status FROM activity_participants")?;
    let participant_rows = part_stmt
        .query_map([], ParticipantRow::from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut card_stmt = conn.prepare("SELECT id, activity_id FROM storage_cards")?;
    let card_rows = card_stmt
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut nc_stmt = conn.prepare(
        "SELECT activity_id, COUNT(*) FROM notes WHERE activity_id IS NOT NULL GROUP BY activity_id",
    )?;
    let note_count_map: HashMap<String, i64> = nc_stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;

    Ok(activity_rows
        .into_iter()
        .map(|row| {
            let mut crew = CrewDto::default();
            let mut crew_copy_statuses: HashMap<String, String> = HashMap::new();
            for item in crew_rows.iter().filter(|item| item.activity_id == row.id) {
                match item.role.as_str() {
                    "photography" => crew.photography.push(item.member_id.clone()),
                    "videography" => crew.videography.push(item.member_id.clone()),
                    "drone" => crew.drone.push(item.member_id.clone()),
                    _ => {}
                }
                crew_copy_statuses.insert(
                    format!("{}:{}", item.role, item.member_id),
                    item.copy_status.clone(),
                );
            }
            let mut participant_ids = Vec::new();
            let mut member_copy_statuses: HashMap<String, String> = HashMap::new();
            for item in participant_rows
                .iter()
                .filter(|item| item.activity_id == row.id)
            {
                participant_ids.push(item.member_id.clone());
                member_copy_statuses.insert(item.member_id.clone(), item.copy_status.clone());
            }
            for mid in crew
                .photography
                .iter()
                .chain(crew.videography.iter())
                .chain(crew.drone.iter())
            {
                member_copy_statuses
                    .entry(mid.clone())
                    .or_insert_with(|| "pending".to_string());
            }
            let storage_card_ids = card_rows
                .iter()
                .filter(|(_, aid)| aid.as_deref() == Some(row.id.as_str()))
                .map(|(cid, _)| cid.clone())
                .collect();
            let note_count = *note_count_map.get(&row.id).unwrap_or(&0);
            ActivityDto {
                id: row.id,
                name: row.name,
                date: row.date,
                location: row.location,
                copy_status: row.copy_status,
                copy_status_updated_by: row.copy_status_updated_by,
                copy_status_updated_at: row.copy_status_updated_at,
                created_by: row.created_by,
                crew,
                participant_ids,
                member_copy_statuses,
                crew_copy_statuses,
                history_card_count: row.history_card_count,
                storage_card_ids,
                note_count,
                created_at: row.created_at,
            }
        })
        .collect())
}

pub fn load_public_member_profile(
    pool: &SqliteDb,
    auth: Option<&AuthUser>,
    member_id: &str,
) -> Result<Option<PublicMemberProfileDto>, ApiError> {
    let row: Option<MemberRow> = pool
        .lock()
        .query_row(
            "SELECT id, student_id, name, nickname, avatar_url, banner_url, cohort, direction, role,
                    is_registered, approval_status, staff_application_status, profile_reviewed,
                    bio, equipment_model_ids, created_at,
                    yunopass_id, yunopass_uid, email, email_verified
             FROM members
             WHERE id = ?",
            params![member_id],
            MemberRow::from_row,
        )
        .optional()?;
    let Some(mut row) = row else {
        return Ok(None);
    };
    let is_admin = auth.map(|u| u.role == "super_admin").unwrap_or(false);
    let is_staff = is_staff_viewer(auth);
    let current_id = auth.map(|u| u.member_id.as_str());
    let is_self = current_id == Some(row.id.as_str());
    let visible_student_id = if is_admin || is_self {
        row.student_id.clone().unwrap_or_default()
    } else {
        String::new()
    };
    if !(is_admin || is_self) {
        row.email = None;
        row.email_verified = 0;
        row.yunopass_id = None;
        row.yunopass_uid = None;
    }
    row.name = display_name_for_viewer(&row.name, &row.nickname, is_staff, is_self);
    let member = member_from_row(row, visible_student_id);

    let notes = load_notes_page(
        pool,
        auth,
        &NotesQuery {
            board: None,
            category: None,
            q: None,
            sort: Some("newest".into()),
            author_id: Some(member_id.into()),
            activity_id: None,
            bookmarked: None,
            page: Some(1),
            page_size: Some(50),
        },
    )?
    .items;

    let all_activities = load_activities(pool)?;
    let activities: Vec<ActivityDto> = all_activities
        .into_iter()
        .filter(|act| {
            act.participant_ids.iter().any(|id| id == member_id)
                || act.crew.photography.iter().any(|id| id == member_id)
                || act.crew.videography.iter().any(|id| id == member_id)
                || act.crew.drone.iter().any(|id| id == member_id)
        })
        .collect();

    let total_likes_received: i64 = {
        let conn = pool.lock();
        if is_staff {
            conn.query_row(
                "SELECT COUNT(*) FROM note_likes nl JOIN notes n ON n.id = nl.note_id WHERE n.author_id = ?",
                params![member_id],
                |r| r.get(0),
            )?
        } else {
            conn.query_row(
                "SELECT COUNT(*) FROM note_likes nl JOIN notes n ON n.id = nl.note_id WHERE n.author_id = ? AND n.is_public = 1",
                params![member_id],
                |r| r.get(0),
            )?
        }
    };

    Ok(Some(PublicMemberProfileDto {
        member,
        notes,
        activities,
        total_likes_received,
    }))
}

#[allow(clippy::too_many_arguments)]
pub fn load_bootstrap(
    pool: &SqliteDb,
    auth: Option<&AuthUser>,
    site: SiteConfigDto,
    yunopass: YunoPassConfigDto,
    registration_settings: RegistrationSettingsDto,
    forum_boards: Vec<ForumBoardDef>,
    forum_categories: Vec<String>,
    carousel: Vec<CarouselSlideDto>,
    role_permissions: HashMap<String, Vec<String>>,
    equipment_brands: Vec<EquipmentBrand>,
) -> Result<BootstrapDto, ApiError> {
    let member_rows: Vec<MemberRow> = {
        let conn = pool.lock();
        let mut stmt = conn.prepare(
            "SELECT id, student_id, name, nickname, avatar_url, banner_url, cohort, direction, role,
                    is_registered, approval_status, staff_application_status, profile_reviewed,
                    bio, equipment_model_ids, created_at,
                    yunopass_id, yunopass_uid, email, email_verified
             FROM members
             ORDER BY created_at ASC",
        )?;
        let rows = stmt
            .query_map([], MemberRow::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    };

    let is_admin = auth.map(|user| user.role == "super_admin").unwrap_or(false);
    let is_staff = is_staff_viewer(auth);
    let current_id = auth.map(|user| user.member_id.as_str());
    let members: Vec<MemberDto> = member_rows
        .into_iter()
        .filter(|row| is_admin || row.approval_status == "approved")
        .map(|mut row| {
            let is_self = current_id == Some(row.id.as_str());
            let visible_student_id = if is_admin || is_self {
                row.student_id.clone().unwrap_or_default()
            } else {
                String::new()
            };
            if !(is_admin || is_self) {
                row.email = None;
                row.email_verified = 0;
                row.yunopass_id = None;
                row.yunopass_uid = None;
            }
            row.name = display_name_for_viewer(&row.name, &row.nickname, is_staff, is_self);
            member_from_row(row, visible_student_id)
        })
        .collect();

    // 未登录游客和已登录游客仅返回对游客公开（is_public = 1）的帖子；台员可见全部帖子
    let recent_note_items = load_notes_page(
        pool,
        auth,
        &NotesQuery {
            board: None,
            category: None,
            q: None,
            sort: Some("latest_reply".into()),
            author_id: None,
            activity_id: None,
            bookmarked: None,
            page: Some(1),
            page_size: Some(30),
        },
    )?
    .items;

    let (total_note_count, total_like_count, total_comment_count): (i64, i64, i64) = {
        let conn = pool.lock();
        if is_staff {
            (
                conn.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))?,
                conn.query_row("SELECT COUNT(*) FROM note_likes", [], |r| r.get(0))?,
                conn.query_row("SELECT COUNT(*) FROM note_comments", [], |r| r.get(0))?,
            )
        } else {
            (
                conn.query_row("SELECT COUNT(*) FROM notes WHERE is_public = 1", [], |r| {
                    r.get(0)
                })?,
                conn.query_row(
                    "SELECT COUNT(*) FROM note_likes nl JOIN notes n ON n.id = nl.note_id WHERE n.is_public = 1",
                    [],
                    |r| r.get(0),
                )?,
                conn.query_row(
                    "SELECT COUNT(*) FROM note_comments nc JOIN notes n ON n.id = nc.note_id WHERE n.is_public = 1",
                    [],
                    |r| r.get(0),
                )?,
            )
        }
    };

    let activities = load_activities(pool)?;

    let (storage_cards, station_gear, gear_loans) = if is_staff {
        let conn = pool.lock();
        let mut card_stmt = conn.prepare(
            "SELECT id, owner_id, label, type, capacity, front_image_url, activity_id, created_at
             FROM storage_cards
             ORDER BY created_at ASC",
        )?;
        let card_rows = card_stmt
            .query_map([], StorageCardRow::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let storage_cards: Vec<StorageCardDto> = card_rows
            .into_iter()
            .map(|row| StorageCardDto {
                id: row.id,
                owner_id: row.owner_id,
                label: row.label,
                capacity: row.capacity,
                card_type: row.card_type,
                front_image: row.front_image_url,
                created_at: row.created_at,
            })
            .collect();

        let mut gear_stmt = conn.prepare(
            "SELECT id, name, category, asset_code, status, notes, created_at
             FROM station_gear
             ORDER BY created_at ASC",
        )?;
        let gear_rows = gear_stmt
            .query_map([], StationGearRow::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut loan_stmt = conn.prepare(
            "SELECT id, gear_id, borrower_id, activity_id, purpose, borrowed_at, due_date, returned_at, status, created_at
             FROM gear_loans
             ORDER BY created_at DESC",
        )?;
        let loan_rows = loan_stmt
            .query_map([], GearLoanRow::from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let gear_loans: Vec<GearLoanDto> = loan_rows
            .into_iter()
            .map(|row| GearLoanDto {
                id: row.id,
                gear_id: row.gear_id,
                borrower_id: row.borrower_id,
                activity_id: row.activity_id,
                purpose: row.purpose,
                borrowed_at: row.borrowed_at,
                due_date: row.due_date,
                returned_at: row.returned_at,
                status: row.status,
                created_at: row.created_at,
            })
            .collect();
        let station_gear: Vec<StationGearDto> = gear_rows
            .into_iter()
            .map(|row| {
                let active = gear_loans
                    .iter()
                    .find(|loan| loan.gear_id == row.id && loan.status == "borrowed");
                StationGearDto {
                    id: row.id,
                    name: row.name,
                    category: row.category,
                    asset_code: row.asset_code,
                    status: row.status,
                    notes: row.notes,
                    created_at: row.created_at,
                    active_loan_id: active.map(|l| l.id.clone()),
                    current_borrower_id: active.map(|l| l.borrower_id.clone()),
                }
            })
            .collect();
        (storage_cards, station_gear, gear_loans)
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };

    let notifications = if let Some(user) = auth {
        load_notifications(pool, &user.member_id)?
    } else {
        Vec::new()
    };
    let unread_count = if let Some(user) = auth {
        pool.lock().query_row(
            "SELECT COUNT(*) FROM notifications WHERE recipient_id = ? AND is_read = 0",
            params![&user.member_id],
            |r| r.get(0),
        )?
    } else {
        0
    };

    let bookmarked_note_ids: Vec<String> = if let Some(user) = auth {
        let conn = pool.lock();
        let mut stmt = conn.prepare(
            "SELECT note_id FROM note_bookmarks WHERE member_id = ? ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map(params![&user.member_id], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows
    } else {
        Vec::new()
    };

    let registration_settings = if is_admin {
        registration_settings
    } else {
        RegistrationSettingsDto {
            mode: registration_settings.mode,
            invite_code: None,
            invite_codes: Vec::new(),
        }
    };

    Ok(BootstrapDto {
        schema_version: 6,
        site,
        members,
        current_user_id: auth.map(|user| user.member_id.clone()),
        notes: recent_note_items,
        total_note_count,
        total_like_count,
        total_comment_count,
        notifications,
        unread_count,
        activities,
        equipment_brands,
        storage_cards,
        station_gear,
        gear_loans,
        carousel,
        roles: seed::roles(),
        permissions: seed::permissions(),
        role_permissions,
        registration_settings,
        forum_boards,
        forum_categories,
        bookmarked_note_ids,
        csrf_token: auth.map(|user| user.csrf_token.clone()),
        is_admin,
        yunopass,
    })
}

pub fn collect_referenced_media_urls(
    pool: &SqliteDb,
    extra_urls: &[String],
) -> Result<HashSet<String>, ApiError> {
    let mut urls = HashSet::new();
    for url in extra_urls {
        if url.starts_with("/media/") || url.starts_with("/api/media/") {
            urls.insert(url.clone());
        }
    }
    let queries = [
        "SELECT avatar_url FROM members WHERE avatar_url IS NOT NULL",
        "SELECT banner_url FROM members WHERE banner_url IS NOT NULL",
        "SELECT media_url FROM notes WHERE media_url IS NOT NULL",
        "SELECT poster_url FROM notes WHERE poster_url IS NOT NULL",
        "SELECT image_url FROM note_comments WHERE image_url IS NOT NULL",
        "SELECT front_image_url FROM storage_cards WHERE front_image_url IS NOT NULL",
        "SELECT original_media_url FROM uploads WHERE original_media_url IS NOT NULL",
    ];
    let conn = pool.lock();
    for sql in queries {
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for url in rows {
            if url.starts_with("/media/") || url.starts_with("/api/media/") {
                urls.insert(url);
            }
        }
    }
    let mut gallery_stmt = conn.prepare(
        "SELECT media_urls FROM notes WHERE media_urls IS NOT NULL AND media_urls != '[]'",
    )?;
    let gallery_rows = gallery_stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for raw in gallery_rows {
        let list = serde_json::from_str::<Vec<String>>(&raw).map_err(|err| {
            ApiError::Internal(format!("解析 notes.media_urls 失败，已中止媒体清理：{err}"))
        })?;
        for url in list {
            if url.starts_with("/media/") || url.starts_with("/api/media/") {
                urls.insert(url);
            }
        }
    }
    let mut variant_stmt =
        conn.prepare("SELECT variants_json FROM uploads WHERE variants_json IS NOT NULL")?;
    let variant_rows = variant_stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    #[derive(serde::Deserialize)]
    struct LegacyVariantRef {
        url: String,
    }
    for raw in variant_rows {
        if let Ok(variants) = serde_json::from_str::<Vec<LegacyVariantRef>>(&raw) {
            for v in variants {
                if v.url.starts_with("/media/") || v.url.starts_with("/api/media/") {
                    urls.insert(v.url);
                }
            }
        }
    }
    Ok(urls)
}

pub async fn remove_media_if_unreferenced(
    pool: &SqliteDb,
    uploads_dir: &Path,
    r2: &crate::storage::R2Storage,
    url: &str,
    extra_referenced_urls: &[String],
) -> Result<bool, ApiError> {
    if !url.starts_with("/media/") && !url.starts_with("/api/media/") {
        return Ok(false);
    }
    let referenced = collect_referenced_media_urls(pool, extra_referenced_urls)?;
    if referenced.contains(url) {
        return Ok(false);
    }
    if url.starts_with("/api/media/") && r2.is_configured() {
        if let Some(key) = crate::storage::R2Storage::key_from_media_url(url) {
            if let Err(err) = r2.delete_object(&key).await {
                tracing::warn!(key = %key, error = %err, "failed to delete unreferenced R2 object");
            }
        }
    } else if url.starts_with("/media/") {
        let rel = url.trim_start_matches("/media/");
        if rel.contains("..") || rel.starts_with('/') || rel.starts_with('\\') {
            return Ok(false);
        }
        let full_path = uploads_dir.join(rel);
        if full_path.is_file() {
            let _ = tokio::fs::remove_file(&full_path).await;
        }
    }
    let _ = pool
        .lock()
        .execute("DELETE FROM uploads WHERE media_url = ?", params![url]);
    Ok(true)
}

pub async fn cleanup_all_orphan_media(
    pool: &SqliteDb,
    uploads_dir: &Path,
    extra_referenced_urls: &[String],
) -> Result<(usize, u64), ApiError> {
    let referenced = collect_referenced_media_urls(pool, extra_referenced_urls)?;
    let mut removed_files = 0_usize;
    let mut freed_bytes = 0_u64;
    if !uploads_dir.is_dir() {
        return Ok((0, 0));
    }
    let mut member_dirs = tokio::fs::read_dir(uploads_dir).await?;
    while let Some(entry) = member_dirs.next_entry().await? {
        let member_path = entry.path();
        if !member_path.is_dir() {
            continue;
        }
        let Some(member_folder) = member_path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let mut files = tokio::fs::read_dir(&member_path).await?;
        while let Some(file_entry) = files.next_entry().await? {
            let file_path = file_entry.path();
            if !file_path.is_file() {
                continue;
            }
            let Some(file_name) = file_path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let url = format!("/media/{member_folder}/{file_name}");
            if !referenced.contains(&url) {
                if let Ok(meta) = tokio::fs::metadata(&file_path).await {
                    freed_bytes += meta.len();
                }
                if tokio::fs::remove_file(&file_path).await.is_ok() {
                    removed_files += 1;
                    let _ = pool
                        .lock()
                        .execute("DELETE FROM uploads WHERE media_url = ?", params![&url]);
                }
            }
        }
    }
    Ok((removed_files, freed_bytes))
}
