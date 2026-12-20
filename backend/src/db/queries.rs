use std::collections::{HashMap, HashSet};
use std::{path::Path, str::FromStr, time::Duration};

use sqlx::{sqlite::SqliteConnectOptions, QueryBuilder, Sqlite, SqlitePool};

use crate::{
    auth::AuthUser,
    error::ApiError,
    models::{
        member_from_row, ActivityDto, ActivityRow, BootstrapDto, CarouselRow, CarouselSlideDto,
        CommentRow, CrewDto, CrewRow, EquipmentBrand, ForumBoardDef, GearLoanDto, GearLoanRow, MemberDto,
        MemberRow, NoteCommentDto, NoteDetailDto, NoteFullRow, NoteSummaryDto, NoteSummaryRow,
        NotesQuery, NotificationDto, NotificationRow, PaginatedNotesDto, ParticipantRow,
        PublicMemberProfileDto, RegistrationSettingsDto, StationGearDto, StationGearRow,
        StorageCardDto, StorageCardRow, YunoPassConfigDto,
    },
    seed,
};

pub struct DbPools {
    pub write: SqlitePool,
    pub read: SqlitePool,
}

pub async fn connect(database_path: &Path) -> anyhow::Result<DbPools> {
    if let Some(parent) = database_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let mig_options = SqliteConnectOptions::from_str(&format!(
        "sqlite://{}",
        database_path.display()
    ))?
    .create_if_missing(true)
    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
    .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
    .foreign_keys(false)
    .busy_timeout(Duration::from_secs(5));
    let mig_pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(mig_options)
        .await?;
    sqlx::migrate!("./migrations").run(&mig_pool).await?;
    mig_pool.close().await;

    let write_options = SqliteConnectOptions::from_str(&format!(
        "sqlite://{}",
        database_path.display()
    ))?
    .create_if_missing(true)
    .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
    .synchronous(sqlx::sqlite::SqliteSynchronous::Normal)
    .foreign_keys(true)
    .busy_timeout(Duration::from_secs(5));
    let write = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(write_options)
        .await?;

    let read_options = SqliteConnectOptions::from_str(&format!(
        "sqlite://{}",
        database_path.display()
    ))?
    .read_only(true)
    .foreign_keys(true)
    .busy_timeout(Duration::from_secs(5));
    let read = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(12)
        .connect_with(read_options)
        .await?;

    Ok(DbPools { write, read })
}

async fn user_note_flags(
    pool: &SqlitePool,
    member_id: Option<&str>,
) -> Result<(HashSet<String>, HashSet<String>), ApiError> {
    let Some(uid) = member_id else {
        return Ok((HashSet::new(), HashSet::new()));
    };
    let liked: Vec<(String,)> =
        sqlx::query_as("SELECT note_id FROM note_likes WHERE member_id = ?")
            .bind(uid)
            .fetch_all(pool)
            .await?;
    let bookmarked: Vec<(String,)> =
        sqlx::query_as("SELECT note_id FROM note_bookmarks WHERE member_id = ?")
            .bind(uid)
            .fetch_all(pool)
            .await?;
    Ok((
        liked.into_iter().map(|(id,)| id).collect(),
        bookmarked.into_iter().map(|(id,)| id).collect(),
    ))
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
        view_count: row.view_count,
        activity_id: row.activity_id,
        external_video_url: row.external_video_url,
        like_count: row.like_count,
        comment_count: row.comment_count,
        liked_by_current_user,
        bookmarked_by_current_user,
    }
}

pub async fn load_notifications(
    pool: &SqlitePool,
    member_id: &str,
) -> Result<Vec<NotificationDto>, ApiError> {
    let rows: Vec<NotificationRow> = sqlx::query_as(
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
    )
    .bind(member_id)
    .fetch_all(pool)
    .await?;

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

pub async fn load_notes_page(
    pool: &SqlitePool,
    auth: Option<&AuthUser>,
    query: &NotesQuery,
) -> Result<PaginatedNotesDto, ApiError> {
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(12).clamp(1, 50);
    let offset = (page - 1) * page_size;
    let current_uid = auth.map(|u| u.member_id.as_str());

    let mut count_qb: QueryBuilder<Sqlite> =
        QueryBuilder::new("SELECT COUNT(*) FROM notes n LEFT JOIN members m ON m.id = n.author_id WHERE 1=1");
    let mut data_qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT n.id, n.title, n.excerpt, n.board, n.category, n.media_type, n.media_url, n.media_urls, n.poster_url,
                n.author_id, n.published_at, n.last_reply_at, n.is_pinned, n.is_featured, n.is_locked,
                n.view_count, n.activity_id, n.external_video_url,
                (SELECT COUNT(*) FROM note_likes nl WHERE nl.note_id = n.id) AS like_count,
                (SELECT COUNT(*) FROM note_comments nc WHERE nc.note_id = n.id) AS comment_count
         FROM notes n
         LEFT JOIN members m ON m.id = n.author_id
         WHERE 1=1",
    );

    if let Some(board) = query.board.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "全部") {
        count_qb.push(" AND n.board = ").push_bind(board);
        data_qb.push(" AND n.board = ").push_bind(board);
    }
    if let Some(cat) = query.category.as_deref().map(str::trim).filter(|s| !s.is_empty() && *s != "全部") {
        count_qb.push(" AND n.category = ").push_bind(cat);
        data_qb.push(" AND n.category = ").push_bind(cat);
    }
    if let Some(author_id) = query.author_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        count_qb.push(" AND n.author_id = ").push_bind(author_id);
        data_qb.push(" AND n.author_id = ").push_bind(author_id);
    }
    if let Some(activity_id) = query.activity_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        count_qb.push(" AND n.activity_id = ").push_bind(activity_id);
        data_qb.push(" AND n.activity_id = ").push_bind(activity_id);
    }
    if query.bookmarked == Some(true) {
        if let Some(uid) = current_uid {
            count_qb
                .push(" AND EXISTS (SELECT 1 FROM note_bookmarks nb WHERE nb.note_id = n.id AND nb.member_id = ")
                .push_bind(uid)
                .push(")");
            data_qb
                .push(" AND EXISTS (SELECT 1 FROM note_bookmarks nb WHERE nb.note_id = n.id AND nb.member_id = ")
                .push_bind(uid)
                .push(")");
        } else {
            count_qb.push(" AND 1=0");
            data_qb.push(" AND 1=0");
        }
    }
    if let Some(q) = query.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if q.chars().count() >= 3 {
            let escaped = format!("\"{}\"", q.replace('"', "\"\""));
            count_qb
                .push(" AND n.id IN (SELECT note_id FROM notes_fts WHERE notes_fts MATCH ")
                .push_bind(escaped.clone())
                .push(")");
            data_qb
                .push(" AND n.id IN (SELECT note_id FROM notes_fts WHERE notes_fts MATCH ")
                .push_bind(escaped)
                .push(")");
        } else {
            let pattern = format!("%{q}%");
            count_qb
                .push(" AND (n.title LIKE ")
                .push_bind(pattern.clone())
                .push(" OR n.content LIKE ")
                .push_bind(pattern.clone())
                .push(" OR m.name LIKE ")
                .push_bind(pattern.clone())
                .push(")");
            data_qb
                .push(" AND (n.title LIKE ")
                .push_bind(pattern.clone())
                .push(" OR n.content LIKE ")
                .push_bind(pattern.clone())
                .push(" OR m.name LIKE ")
                .push_bind(pattern)
                .push(")");
        }
    }

    let order_clause = if query.author_id.as_deref().map(str::trim).is_some_and(|v| !v.is_empty()) {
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
    data_qb.push(order_clause);
    data_qb.push(" LIMIT ").push_bind(page_size);
    data_qb.push(" OFFSET ").push_bind(offset);

    let total: (i64,) = count_qb.build_query_as().fetch_one(pool).await?;
    let rows: Vec<NoteSummaryRow> = data_qb.build_query_as().fetch_all(pool).await?;
    let (liked, bookmarked) = user_note_flags(pool, current_uid).await?;
    let items = rows
        .into_iter()
        .map(|row| map_note_summary(row, &liked, &bookmarked))
        .collect();

    Ok(PaginatedNotesDto {
        items,
        total: total.0,
        page,
        page_size,
    })
}

pub async fn load_note_detail(
    pool: &SqlitePool,
    auth: Option<&AuthUser>,
    note_id: &str,
    increment_view: bool,
) -> Result<Option<NoteDetailDto>, ApiError> {
    if increment_view {
        sqlx::query("UPDATE notes SET view_count = view_count + 1 WHERE id = ?")
            .bind(note_id)
            .execute(pool)
            .await?;
    }
    let row: Option<NoteFullRow> = sqlx::query_as(
        "SELECT id, title, excerpt, content, board, category, media_type, media_url, media_urls, poster_url,
                author_id, published_at, last_reply_at, is_pinned, is_featured, is_locked,
                view_count, activity_id, external_video_url
         FROM notes
         WHERE id = ?",
    )
    .bind(note_id)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };

    let current_uid = auth.map(|u| u.member_id.as_str());
    let liked_rows: Vec<(String,)> =
        sqlx::query_as("SELECT member_id FROM note_likes WHERE note_id = ?")
            .bind(note_id)
            .fetch_all(pool)
            .await?;
    let liked_by_ids: Vec<String> = liked_rows.into_iter().map(|(id,)| id).collect();
    let liked_by_current_user = current_uid
        .map(|uid| liked_by_ids.iter().any(|id| id == uid))
        .unwrap_or(false);

    let bookmarked_by_current_user = if let Some(uid) = current_uid {
        let exists: Option<(i64,)> = sqlx::query_as(
            "SELECT 1 FROM note_bookmarks WHERE note_id = ? AND member_id = ?",
        )
        .bind(note_id)
        .bind(uid)
        .fetch_optional(pool)
        .await?;
        exists.is_some()
    } else {
        false
    };

    let subscribed_by_current_user = if let Some(uid) = current_uid {
        let exists: Option<(i64,)> = sqlx::query_as(
            "SELECT 1 FROM note_subscriptions WHERE note_id = ? AND member_id = ?",
        )
        .bind(note_id)
        .bind(uid)
        .fetch_optional(pool)
        .await?;
        exists.is_some()
    } else {
        false
    };

    let comment_rows: Vec<CommentRow> = sqlx::query_as(
        "SELECT id, note_id, author_id, content, image_url, reply_to_id, created_at
         FROM note_comments
         WHERE note_id = ?
         ORDER BY created_at ASC",
    )
    .bind(note_id)
    .fetch_all(pool)
    .await?;

    let comment_like_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT cl.comment_id, cl.member_id
         FROM note_comment_likes cl
         JOIN note_comments nc ON nc.id = cl.comment_id
         WHERE nc.note_id = ?",
    )
    .bind(note_id)
    .fetch_all(pool)
    .await?;
    let mut comment_like_counts: HashMap<String, i64> = HashMap::new();
    let mut current_liked_comments: HashSet<String> = HashSet::new();
    for (cid, mid) in comment_like_rows {
        *comment_like_counts.entry(cid.clone()).or_insert(0) += 1;
        if current_uid == Some(mid.as_str()) {
            current_liked_comments.insert(cid);
        }
    }

    let comments: Vec<NoteCommentDto> = comment_rows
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

    let like_count = liked_by_ids.len() as i64;
    let comment_count = comments.len() as i64;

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

pub async fn load_activities(pool: &SqlitePool) -> Result<Vec<ActivityDto>, ApiError> {
    let activity_rows: Vec<ActivityRow> = sqlx::query_as(
        "SELECT id, name, date, location, copy_status, copy_status_updated_by, copy_status_updated_at,
                created_by, history_card_count, created_at
         FROM activities
         ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;
    let crew_rows: Vec<CrewRow> =
        sqlx::query_as("SELECT activity_id, member_id, role, copy_status FROM activity_crew")
            .fetch_all(pool)
            .await?;
    let participant_rows: Vec<ParticipantRow> =
        sqlx::query_as("SELECT activity_id, member_id, copy_status FROM activity_participants")
            .fetch_all(pool)
            .await?;
    let card_rows: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT id, activity_id FROM storage_cards")
            .fetch_all(pool)
            .await?;
    let note_counts: Vec<(String, i64)> = sqlx::query_as(
        "SELECT activity_id, COUNT(*) FROM notes WHERE activity_id IS NOT NULL GROUP BY activity_id",
    )
    .fetch_all(pool)
    .await?;
    let note_count_map: HashMap<String, i64> = note_counts.into_iter().collect();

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
                member_copy_statuses
                    .insert(item.member_id.clone(), item.copy_status.clone());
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

pub async fn load_public_member_profile(
    pool: &SqlitePool,
    auth: Option<&AuthUser>,
    member_id: &str,
) -> Result<Option<PublicMemberProfileDto>, ApiError> {
    let row: Option<MemberRow> = sqlx::query_as(
        "SELECT id, student_id, name, avatar_url, banner_url, cohort, direction, role,
                is_registered, approval_status, bio, equipment_model_ids, created_at,
                yunopass_id, yunopass_uid, email, email_verified
         FROM members
         WHERE id = ?",
    )
    .bind(member_id)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let is_admin = auth.map(|u| u.role == "super_admin").unwrap_or(false);
    let current_id = auth.map(|u| u.member_id.as_str());
    let visible_student_id = if is_admin || current_id == Some(row.id.as_str()) {
        row.student_id.clone().unwrap_or_default()
    } else {
        String::new()
    };
    let member = member_from_row(row, visible_student_id);

    let notes = if auth.is_some() {
        load_notes_page(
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
        )
        .await?
        .items
    } else {
        Vec::new()
    };

    let all_activities = load_activities(pool).await?;
    let activities: Vec<ActivityDto> = all_activities
        .into_iter()
        .filter(|act| {
            act.participant_ids.iter().any(|id| id == member_id)
                || act.crew.photography.iter().any(|id| id == member_id)
                || act.crew.videography.iter().any(|id| id == member_id)
                || act.crew.drone.iter().any(|id| id == member_id)
        })
        .collect();

    let total_likes_received: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM note_likes nl JOIN notes n ON n.id = nl.note_id WHERE n.author_id = ?",
    )
    .bind(member_id)
    .fetch_one(pool)
    .await?;

    Ok(Some(PublicMemberProfileDto {
        member,
        notes,
        activities,
        total_likes_received,
    }))
}

pub async fn load_registration_settings(
    pool: &SqlitePool,
    include_secret: bool,
) -> Result<RegistrationSettingsDto, ApiError> {
    let mode_row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM site_settings WHERE key = 'registration_mode'")
            .fetch_optional(pool)
            .await?;
    let mode = mode_row
        .map(|(v,)| v)
        .filter(|v| matches!(v.as_str(), "open" | "invite" | "approval"))
        .unwrap_or_else(|| "open".into());
    let invite_code = if include_secret {
        let code_row: Option<(String,)> =
            sqlx::query_as("SELECT value FROM site_settings WHERE key = 'registration_invite_code'")
                .fetch_optional(pool)
                .await?;
        Some(code_row.map(|(v,)| v).unwrap_or_else(|| "YMTV2026".into()))
    } else {
        None
    };
    Ok(RegistrationSettingsDto { mode, invite_code })
}

pub fn default_forum_boards() -> Vec<ForumBoardDef> {
    vec![
        ForumBoardDef { name: "公告与版规".into(), description: "台内通知、招新公告与规范".into() },
        ForumBoardDef { name: "成片展映".into(), description: "校园摄影、微电影与短片作品".into() },
        ForumBoardDef { name: "活动筹备".into(), description: "策划讨论、机位招募与返图".into() },
        ForumBoardDef { name: "技术交流".into(), description: "剪辑调色、灯光收音与航拍".into() },
        ForumBoardDef { name: "器材讨论".into(), description: "相机镜头、稳定器与配装交流".into() },
        ForumBoardDef { name: "台内灌水".into(), description: "幕后花絮与校园日常交流".into() },
    ]
}

pub fn default_forum_categories() -> Vec<String> {
    vec![
        "风光", "夜景", "植物", "动物", "Vlog", "航拍",
        "视频", "采访", "文案", "剪辑", "趣闻", "延时摄影",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

pub async fn load_forum_taxonomy(
    pool: &SqlitePool,
) -> Result<(Vec<ForumBoardDef>, Vec<String>), ApiError> {
    let boards_row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM site_settings WHERE key = 'forum_boards'")
            .fetch_optional(pool)
            .await?;
    let boards = boards_row
        .and_then(|(raw,)| serde_json::from_str::<Vec<ForumBoardDef>>(&raw).ok())
        .filter(|list| !list.is_empty())
        .unwrap_or_else(default_forum_boards);

    let cats_row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM site_settings WHERE key = 'forum_categories'")
            .fetch_optional(pool)
            .await?;
    let categories = cats_row
        .and_then(|(raw,)| serde_json::from_str::<Vec<String>>(&raw).ok())
        .filter(|list| !list.is_empty())
        .unwrap_or_else(default_forum_categories);

    Ok((boards, categories))
}

pub async fn load_bootstrap(
    pool: &SqlitePool,
    auth: Option<&AuthUser>,
    yunopass: YunoPassConfigDto,
) -> Result<BootstrapDto, ApiError> {
    let member_rows: Vec<MemberRow> = sqlx::query_as(
        "SELECT id, student_id, name, avatar_url, banner_url, cohort, direction, role,
                is_registered, approval_status, bio, equipment_model_ids, created_at,
                yunopass_id, yunopass_uid, email, email_verified
         FROM members
         ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await?;

    let is_admin = auth.map(|user| user.role == "super_admin").unwrap_or(false);
    let current_id = auth.map(|user| user.member_id.as_str());
    let members: Vec<MemberDto> = member_rows
        .into_iter()
        .filter(|row| is_admin || row.approval_status == "approved")
        .map(|row| {
            let visible_student_id = if is_admin || current_id == Some(row.id.as_str()) {
                row.student_id.clone().unwrap_or_default()
            } else {
                String::new()
            };
            member_from_row(row, visible_student_id)
        })
        .collect();

    // 未登录不返回论坛帖子列表，仅登录后可见
    let recent_note_items = if auth.is_some() {
        load_notes_page(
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
        )
        .await?
        .items
    } else {
        Vec::new()
    };

    let total_note_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM notes")
        .fetch_one(pool)
        .await?;
    let total_like_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM note_likes")
        .fetch_one(pool)
        .await?;
    let total_comment_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM note_comments")
        .fetch_one(pool)
        .await?;

    let activities = load_activities(pool).await?;

    let card_rows: Vec<StorageCardRow> = sqlx::query_as(
        "SELECT id, owner_id, label, type, capacity, front_image_url, activity_id, created_at
         FROM storage_cards
         ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await?;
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

    let gear_rows: Vec<StationGearRow> = sqlx::query_as(
        "SELECT id, name, category, asset_code, status, notes, created_at
         FROM station_gear
         ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await?;
    let loan_rows: Vec<GearLoanRow> = sqlx::query_as(
        "SELECT id, gear_id, borrower_id, activity_id, purpose, borrowed_at, due_date, returned_at, status, created_at
         FROM gear_loans
         ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;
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

    let carousel_rows: Vec<CarouselRow> = sqlx::query_as(
        "SELECT id, title, summary, image_url, link, online, \"order\" AS \"order\", created_at
         FROM carousel_slides
         ORDER BY \"order\" ASC",
    )
    .fetch_all(pool)
    .await?;
    let carousel: Vec<CarouselSlideDto> = carousel_rows
        .into_iter()
        .map(|row| CarouselSlideDto {
            id: row.id,
            image: row.image_url,
            title: row.title,
            summary: row.summary,
            link: row.link,
            online: row.online != 0,
            order: row.sort_order,
        })
        .collect();

    let notifications = if let Some(user) = auth {
        load_notifications(pool, &user.member_id).await?
    } else {
        Vec::new()
    };
    let unread_count = if let Some(user) = auth {
        sqlx::query_scalar(
            "SELECT COUNT(*) FROM notifications WHERE recipient_id = ? AND is_read = 0",
        )
        .bind(&user.member_id)
        .fetch_one(pool)
        .await?
    } else {
        0
    };

    let bookmarked_note_ids: Vec<String> = if let Some(user) = auth {
        sqlx::query_as::<_, (String,)>(
            "SELECT note_id FROM note_bookmarks WHERE member_id = ? ORDER BY created_at DESC",
        )
        .bind(&user.member_id)
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(|(id,)| id)
        .collect()
    } else {
        Vec::new()
    };

    let permission_rows: Vec<(String, String)> =
        sqlx::query_as("SELECT role, permission_ids FROM role_permissions")
            .fetch_all(pool)
            .await?;
    let mut role_permissions = seed::default_role_permissions();
    for (role, raw) in permission_rows {
        role_permissions.insert(role, serde_json::from_str(&raw).unwrap_or_default());
    }

    let equipment_row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM site_settings WHERE key = 'equipment_catalog'")
            .fetch_optional(pool)
            .await?;
    let equipment_brands: Vec<EquipmentBrand> = equipment_row
        .and_then(|(raw,)| serde_json::from_str(&raw).ok())
        .unwrap_or_else(seed::default_equipment);

    let registration_settings = load_registration_settings(pool, is_admin).await?;
    let (forum_boards, forum_categories) = load_forum_taxonomy(pool).await?;

    Ok(BootstrapDto {
        schema_version: 6,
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

pub async fn collect_referenced_media_urls(pool: &SqlitePool) -> Result<HashSet<String>, ApiError> {
    let mut urls = HashSet::new();
    let queries = [
        "SELECT avatar_url FROM members WHERE avatar_url IS NOT NULL",
        "SELECT banner_url FROM members WHERE banner_url IS NOT NULL",
        "SELECT media_url FROM notes WHERE media_url IS NOT NULL",
        "SELECT poster_url FROM notes WHERE poster_url IS NOT NULL",
        "SELECT image_url FROM note_comments WHERE image_url IS NOT NULL",
        "SELECT front_image_url FROM storage_cards WHERE front_image_url IS NOT NULL",
        "SELECT image_url FROM carousel_slides WHERE image_url IS NOT NULL",
        "SELECT original_media_url FROM uploads WHERE original_media_url IS NOT NULL",
    ];
    for sql in queries {
        let rows: Vec<(String,)> = sqlx::query_as(sql).fetch_all(pool).await?;
        for (url,) in rows {
            if url.starts_with("/media/") || url.starts_with("/api/media/") {
                urls.insert(url);
            }
        }
    }
    let gallery_rows: Vec<(String,)> =
        sqlx::query_as("SELECT media_urls FROM notes WHERE media_urls IS NOT NULL AND media_urls != '[]'")
            .fetch_all(pool)
            .await?;
    for (raw,) in gallery_rows {
        let list = serde_json::from_str::<Vec<String>>(&raw)
            .map_err(|err| ApiError::Internal(format!("解析 notes.media_urls 失败，已中止媒体清理：{err}")))?;
        for url in list {
            if url.starts_with("/media/") || url.starts_with("/api/media/") {
                urls.insert(url);
            }
        }
    }
    let variant_rows: Vec<(String,)> =
        sqlx::query_as("SELECT variants_json FROM uploads WHERE variants_json IS NOT NULL")
            .fetch_all(pool)
            .await?;
    #[derive(serde::Deserialize)]
    struct LegacyVariantRef {
        url: String,
    }
    for (raw,) in variant_rows {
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
    pool: &SqlitePool,
    uploads_dir: &Path,
    url: &str,
) -> Result<bool, ApiError> {
    if !url.starts_with("/media/") && !url.starts_with("/api/media/") {
        return Ok(false);
    }
    let referenced = collect_referenced_media_urls(pool).await?;
    if referenced.contains(url) {
        return Ok(false);
    }
    if url.starts_with("/media/") {
        let rel = url.trim_start_matches("/media/");
        if rel.contains("..") || rel.starts_with('/') || rel.starts_with('\\') {
            return Ok(false);
        }
        let full_path = uploads_dir.join(rel);
        if full_path.is_file() {
            let _ = tokio::fs::remove_file(&full_path).await;
        }
    }
    let _ = sqlx::query("DELETE FROM uploads WHERE media_url = ?")
        .bind(url)
        .execute(pool)
        .await;
    Ok(true)
}

pub async fn cleanup_all_orphan_media(
    pool: &SqlitePool,
    uploads_dir: &Path,
) -> Result<(usize, u64), ApiError> {
    let referenced = collect_referenced_media_urls(pool).await?;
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
                    let _ = sqlx::query("DELETE FROM uploads WHERE media_url = ?")
                        .bind(&url)
                        .execute(pool)
                        .await;
                }
            }
        }
    }
    Ok((removed_files, freed_bytes))
}
