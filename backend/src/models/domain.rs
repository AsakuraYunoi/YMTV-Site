use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MemberDto {
    pub id: String,
    pub name: String,
    pub nickname: String,
    pub student_id: String,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub cohort: i64,
    pub direction: String,
    pub role: String,
    pub is_registered: bool,
    pub approval_status: String,
    pub staff_application_status: String,
    pub profile_reviewed: bool,
    pub bio: String,
    pub equipment_model_ids: Vec<String>,
    pub created_at: String,
    pub yunopass_id: Option<String>,
    pub yunopass_uid: Option<i64>,
    pub email: Option<String>,
    pub email_verified: bool,
}

#[derive(Debug)]
pub struct MemberRow {
    pub id: String,
    pub student_id: Option<String>,
    pub name: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub cohort: i64,
    pub direction: String,
    pub role: String,
    pub is_registered: i64,
    pub approval_status: String,
    pub staff_application_status: String,
    pub profile_reviewed: i64,
    pub bio: String,
    pub equipment_model_ids: String,
    pub created_at: String,
    pub yunopass_id: Option<String>,
    pub yunopass_uid: Option<i64>,
    pub email: Option<String>,
    pub email_verified: i64,
}

impl MemberRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            student_id: row.get("student_id")?,
            name: row.get("name")?,
            nickname: row.get("nickname")?,
            avatar_url: row.get("avatar_url")?,
            banner_url: row.get("banner_url")?,
            cohort: row.get("cohort")?,
            direction: row.get("direction")?,
            role: row.get("role")?,
            is_registered: row.get("is_registered")?,
            approval_status: row.get("approval_status")?,
            staff_application_status: row.get("staff_application_status")?,
            profile_reviewed: row.get("profile_reviewed")?,
            bio: row.get("bio")?,
            equipment_model_ids: row.get("equipment_model_ids")?,
            created_at: row.get("created_at")?,
            yunopass_id: row.get("yunopass_id")?,
            yunopass_uid: row.get("yunopass_uid")?,
            email: row.get("email")?,
            email_verified: row.get("email_verified")?,
        })
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NoteCommentDto {
    pub id: String,
    pub author_id: String,
    pub content: String,
    pub image_url: Option<String>,
    pub created_at: String,
    pub reply_to_id: Option<String>,
    pub like_count: i64,
    pub liked_by_current_user: bool,
    pub floor: i64,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NoteSummaryDto {
    pub id: String,
    pub title: String,
    pub excerpt: String,
    pub board: String,
    pub category: String,
    pub media_type: String,
    pub media_src: String,
    pub media_urls: Vec<String>,
    pub poster: String,
    pub author_id: String,
    pub published_at: String,
    pub last_reply_at: String,
    pub is_pinned: bool,
    pub is_featured: bool,
    pub is_locked: bool,
    pub is_public: bool,
    pub view_count: i64,
    pub activity_id: Option<String>,
    pub external_video_url: Option<String>,
    pub like_count: i64,
    pub comment_count: i64,
    pub liked_by_current_user: bool,
    pub bookmarked_by_current_user: bool,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NoteDetailDto {
    pub id: String,
    pub title: String,
    pub excerpt: String,
    pub content: String,
    pub board: String,
    pub category: String,
    pub media_type: String,
    pub media_src: String,
    pub media_urls: Vec<String>,
    pub poster: String,
    pub author_id: String,
    pub published_at: String,
    pub last_reply_at: String,
    pub is_pinned: bool,
    pub is_featured: bool,
    pub is_locked: bool,
    pub is_public: bool,
    pub view_count: i64,
    pub activity_id: Option<String>,
    pub external_video_url: Option<String>,
    pub liked_by_ids: Vec<String>,
    pub like_count: i64,
    pub comment_count: i64,
    pub liked_by_current_user: bool,
    pub bookmarked_by_current_user: bool,
    pub subscribed_by_current_user: bool,
    pub comments: Vec<NoteCommentDto>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PaginatedNotesDto {
    pub items: Vec<NoteSummaryDto>,
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
}

#[derive(Debug)]
pub struct NoteSummaryRow {
    pub id: String,
    pub title: String,
    pub excerpt: String,
    pub board: String,
    pub category: String,
    pub media_type: String,
    pub media_url: String,
    pub media_urls: String,
    pub poster_url: String,
    pub author_id: String,
    pub published_at: String,
    pub last_reply_at: String,
    pub is_pinned: i64,
    pub is_featured: i64,
    pub is_locked: i64,
    pub is_public: i64,
    pub view_count: i64,
    pub activity_id: Option<String>,
    pub external_video_url: Option<String>,
    pub like_count: i64,
    pub comment_count: i64,
}

impl NoteSummaryRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            title: row.get("title")?,
            excerpt: row.get("excerpt")?,
            board: row.get("board")?,
            category: row.get("category")?,
            media_type: row.get("media_type")?,
            media_url: row.get("media_url")?,
            media_urls: row.get("media_urls")?,
            poster_url: row.get("poster_url")?,
            author_id: row.get("author_id")?,
            published_at: row.get("published_at")?,
            last_reply_at: row.get("last_reply_at")?,
            is_pinned: row.get("is_pinned")?,
            is_featured: row.get("is_featured")?,
            is_locked: row.get("is_locked")?,
            is_public: row.get("is_public")?,
            view_count: row.get("view_count")?,
            activity_id: row.get("activity_id")?,
            external_video_url: row.get("external_video_url")?,
            like_count: row.get("like_count")?,
            comment_count: row.get("comment_count")?,
        })
    }
}

#[derive(Debug)]
pub struct NoteFullRow {
    pub id: String,
    pub title: String,
    pub excerpt: String,
    pub content: String,
    pub board: String,
    pub category: String,
    pub media_type: String,
    pub media_url: String,
    pub media_urls: String,
    pub poster_url: String,
    pub author_id: String,
    pub published_at: String,
    pub last_reply_at: String,
    pub is_pinned: i64,
    pub is_featured: i64,
    pub is_locked: i64,
    pub is_public: i64,
    pub view_count: i64,
    pub activity_id: Option<String>,
    pub external_video_url: Option<String>,
}

impl NoteFullRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            title: row.get("title")?,
            excerpt: row.get("excerpt")?,
            content: row.get("content")?,
            board: row.get("board")?,
            category: row.get("category")?,
            media_type: row.get("media_type")?,
            media_url: row.get("media_url")?,
            media_urls: row.get("media_urls")?,
            poster_url: row.get("poster_url")?,
            author_id: row.get("author_id")?,
            published_at: row.get("published_at")?,
            last_reply_at: row.get("last_reply_at")?,
            is_pinned: row.get("is_pinned")?,
            is_featured: row.get("is_featured")?,
            is_locked: row.get("is_locked")?,
            is_public: row.get("is_public")?,
            view_count: row.get("view_count")?,
            activity_id: row.get("activity_id")?,
            external_video_url: row.get("external_video_url")?,
        })
    }
}

#[derive(Debug)]
pub struct CommentRow {
    pub id: String,
    #[allow(dead_code)]
    pub note_id: String,
    pub author_id: String,
    pub content: String,
    pub image_url: Option<String>,
    pub reply_to_id: Option<String>,
    pub created_at: String,
}

impl CommentRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            note_id: row.get("note_id")?,
            author_id: row.get("author_id")?,
            content: row.get("content")?,
            image_url: row.get("image_url")?,
            reply_to_id: row.get("reply_to_id")?,
            created_at: row.get("created_at")?,
        })
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct NotificationDto {
    pub id: String,
    pub recipient_id: String,
    pub actor_id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub created_at: String,
    pub read: bool,
    pub note_id: Option<String>,
    pub note_title: Option<String>,
    pub note_poster: Option<String>,
    pub comment_id: Option<String>,
    pub comment_content: Option<String>,
    pub comment_image: Option<String>,
    pub activity_id: Option<String>,
    pub activity_name: Option<String>,
    pub gear_loan_id: Option<String>,
    pub gear_name: Option<String>,
    pub loan_due_date: Option<String>,
    pub loan_purpose: Option<String>,
    pub loan_status: Option<String>,
}

#[derive(Debug)]
pub struct NotificationRow {
    pub id: String,
    pub recipient_id: String,
    pub actor_id: String,
    pub kind: String,
    pub note_id: Option<String>,
    pub note_title: Option<String>,
    pub note_poster: Option<String>,
    pub comment_id: Option<String>,
    pub comment_content: Option<String>,
    pub comment_image: Option<String>,
    pub activity_id: Option<String>,
    pub activity_name: Option<String>,
    pub gear_loan_id: Option<String>,
    pub gear_name: Option<String>,
    pub loan_due_date: Option<String>,
    pub loan_purpose: Option<String>,
    pub loan_status: Option<String>,
    pub is_read: i64,
    pub created_at: String,
}

impl NotificationRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            recipient_id: row.get("recipient_id")?,
            actor_id: row.get("actor_id")?,
            kind: row.get("type")?,
            note_id: row.get("note_id")?,
            note_title: row.get("note_title")?,
            note_poster: row.get("note_poster")?,
            comment_id: row.get("comment_id")?,
            comment_content: row.get("comment_content")?,
            comment_image: row.get("comment_image")?,
            activity_id: row.get("activity_id")?,
            activity_name: row.get("activity_name")?,
            gear_loan_id: row.get("gear_loan_id")?,
            gear_name: row.get("gear_name")?,
            loan_due_date: row.get("loan_due_date")?,
            loan_purpose: row.get("loan_purpose")?,
            loan_status: row.get("loan_status")?,
            is_read: row.get("is_read")?,
            created_at: row.get("created_at")?,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CrewDto {
    #[serde(default)]
    pub photography: Vec<String>,
    #[serde(default)]
    pub videography: Vec<String>,
    #[serde(default)]
    pub drone: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDto {
    pub id: String,
    pub name: String,
    pub date: String,
    pub location: String,
    pub copy_status: String,
    pub copy_status_updated_by: Option<String>,
    pub copy_status_updated_at: Option<String>,
    pub created_by: Option<String>,
    pub crew: CrewDto,
    pub participant_ids: Vec<String>,
    pub member_copy_statuses: HashMap<String, String>,
    pub crew_copy_statuses: HashMap<String, String>,
    pub history_card_count: Option<i64>,
    pub storage_card_ids: Vec<String>,
    pub note_count: i64,
    pub created_at: String,
}

#[derive(Debug)]
pub struct ActivityRow {
    pub id: String,
    pub name: String,
    pub date: String,
    pub location: String,
    pub copy_status: String,
    pub copy_status_updated_by: Option<String>,
    pub copy_status_updated_at: Option<String>,
    pub created_by: Option<String>,
    pub history_card_count: Option<i64>,
    pub created_at: String,
}

impl ActivityRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            date: row.get("date")?,
            location: row.get("location")?,
            copy_status: row.get("copy_status")?,
            copy_status_updated_by: row.get("copy_status_updated_by")?,
            copy_status_updated_at: row.get("copy_status_updated_at")?,
            created_by: row.get("created_by")?,
            history_card_count: row.get("history_card_count")?,
            created_at: row.get("created_at")?,
        })
    }
}

#[derive(Debug)]
pub struct CrewRow {
    pub activity_id: String,
    pub member_id: String,
    pub role: String,
    pub copy_status: String,
}

impl CrewRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            activity_id: row.get("activity_id")?,
            member_id: row.get("member_id")?,
            role: row.get("role")?,
            copy_status: row.get("copy_status")?,
        })
    }
}

#[derive(Debug)]
pub struct ParticipantRow {
    pub activity_id: String,
    pub member_id: String,
    pub copy_status: String,
}

impl ParticipantRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            activity_id: row.get("activity_id")?,
            member_id: row.get("member_id")?,
            copy_status: row.get("copy_status")?,
        })
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StorageCardDto {
    pub id: String,
    pub owner_id: String,
    pub label: String,
    pub capacity: String,
    #[serde(rename = "type")]
    pub card_type: String,
    pub front_image: Option<String>,
    pub created_at: String,
}

#[derive(Debug)]
pub struct StorageCardRow {
    pub id: String,
    pub owner_id: String,
    pub label: String,
    pub card_type: String,
    pub capacity: String,
    pub front_image_url: Option<String>,
    #[allow(dead_code)]
    pub activity_id: Option<String>,
    pub created_at: String,
}

impl StorageCardRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            owner_id: row.get("owner_id")?,
            label: row.get("label")?,
            card_type: row.get("type")?,
            capacity: row.get("capacity")?,
            front_image_url: row.get("front_image_url")?,
            activity_id: row.get("activity_id")?,
            created_at: row.get("created_at")?,
        })
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StationGearDto {
    pub id: String,
    pub name: String,
    pub category: String,
    pub asset_code: String,
    pub status: String,
    pub notes: String,
    pub created_at: String,
    pub active_loan_id: Option<String>,
    pub current_borrower_id: Option<String>,
}

#[derive(Debug)]
pub struct StationGearRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub asset_code: String,
    pub status: String,
    pub notes: String,
    pub created_at: String,
}

impl StationGearRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            name: row.get("name")?,
            category: row.get("category")?,
            asset_code: row.get("asset_code")?,
            status: row.get("status")?,
            notes: row.get("notes")?,
            created_at: row.get("created_at")?,
        })
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GearLoanDto {
    pub id: String,
    pub gear_id: String,
    pub borrower_id: String,
    pub activity_id: Option<String>,
    pub purpose: String,
    pub borrowed_at: String,
    pub due_date: String,
    pub returned_at: Option<String>,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug)]
pub struct GearLoanRow {
    pub id: String,
    pub gear_id: String,
    pub borrower_id: String,
    pub activity_id: Option<String>,
    pub purpose: String,
    pub borrowed_at: String,
    pub due_date: String,
    pub returned_at: Option<String>,
    pub status: String,
    pub created_at: String,
}

impl GearLoanRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            gear_id: row.get("gear_id")?,
            borrower_id: row.get("borrower_id")?,
            activity_id: row.get("activity_id")?,
            purpose: row.get("purpose")?,
            borrowed_at: row.get("borrowed_at")?,
            due_date: row.get("due_date")?,
            returned_at: row.get("returned_at")?,
            status: row.get("status")?,
            created_at: row.get("created_at")?,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CarouselSlideDto {
    pub id: String,
    pub image: String,
    pub title: String,
    pub summary: String,
    pub link: String,
    pub online: bool,
    pub order: i64,
}

#[derive(Debug)]
pub struct CarouselRow {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub image_url: String,
    pub link: String,
    pub online: i64,
    pub sort_order: i64,
}

impl CarouselRow {
    pub fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            title: row.get("title")?,
            summary: row.get("summary")?,
            image_url: row.get("image_url")?,
            link: row.get("link")?,
            online: row.get("online")?,
            sort_order: row.get("order")?,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EquipmentModel {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EquipmentCategory {
    pub id: String,
    pub name: String,
    pub models: Vec<EquipmentModel>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EquipmentBrand {
    pub id: String,
    pub name: String,
    pub categories: Vec<EquipmentCategory>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RoleDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PermissionDefinition {
    pub id: String,
    pub label: String,
    pub group: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationSettingsDto {
    pub mode: String,
    pub invite_code: Option<String>,
    pub invite_codes: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PublicMemberProfileDto {
    pub member: MemberDto,
    pub notes: Vec<NoteSummaryDto>,
    pub activities: Vec<ActivityDto>,
    pub total_likes_received: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ForumBoardDef {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct ForumTaxonomyInput {
    pub boards: Vec<ForumBoardDef>,
    pub categories: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct YunoPassConfigDto {
    pub base_url: String,
    pub client_id: String,
    pub pool_id: String,
    pub turnstile_site_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YunoPassExchangeInput {
    pub token: String,
    #[serde(default)]
    pub apply_for_staff: bool,
    pub nickname: Option<String>,
    pub student_id: Option<String>,
    pub name: Option<String>,
    pub cohort: Option<i64>,
    pub position: Option<String>,
    pub invite_code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffApplicationInput {
    pub student_id: String,
    pub name: String,
    pub cohort: i64,
    pub position: String,
    pub invite_code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingProfileInput {
    pub nickname: Option<String>,
    pub student_id: Option<String>,
    pub name: Option<String>,
    pub token: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YunoPassSyncEmailInput {
    pub token: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SiteConfigDto {
    pub name: String,
    pub description: String,
    pub favicon_url: String,
    pub logo_url: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapDto {
    pub schema_version: i64,
    pub site: SiteConfigDto,
    pub members: Vec<MemberDto>,
    pub current_user_id: Option<String>,
    pub notes: Vec<NoteSummaryDto>,
    pub total_note_count: i64,
    pub total_like_count: i64,
    pub total_comment_count: i64,
    pub notifications: Vec<NotificationDto>,
    pub unread_count: i64,
    pub activities: Vec<ActivityDto>,
    pub equipment_brands: Vec<EquipmentBrand>,
    pub storage_cards: Vec<StorageCardDto>,
    pub station_gear: Vec<StationGearDto>,
    pub gear_loans: Vec<GearLoanDto>,
    pub carousel: Vec<CarouselSlideDto>,
    pub roles: Vec<RoleDefinition>,
    pub permissions: Vec<PermissionDefinition>,
    pub role_permissions: std::collections::HashMap<String, Vec<String>>,
    pub registration_settings: RegistrationSettingsDto,
    pub forum_boards: Vec<ForumBoardDef>,
    pub forum_categories: Vec<String>,
    pub bookmarked_note_ids: Vec<String>,
    pub csrf_token: Option<String>,
    pub is_admin: bool,
    pub yunopass: YunoPassConfigDto,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginInput {
    pub student_id: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterInput {
    pub name: String,
    pub student_id: String,
    pub password: String,
    pub cohort: i64,
    pub position: String,
    pub invite_code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ProfilePatch {
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub cohort: Option<i64>,
    pub bio: Option<String>,
    pub nickname: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileEquipmentInput {
    pub model_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInput {
    #[serde(default)]
    pub title: String,
    pub board: Option<String>,
    pub category: String,
    #[serde(default)]
    pub content: String,
    pub media_type: String,
    pub media_src: String,
    #[serde(default)]
    pub media_urls: Option<Vec<String>>,
    pub poster: String,
    pub activity_id: Option<String>,
    pub external_video_url: Option<String>,
    #[serde(default)]
    pub is_public: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotePatch {
    pub title: Option<String>,
    pub board: Option<String>,
    pub category: Option<String>,
    pub content: Option<String>,
    pub activity_id: Option<Option<String>>,
    pub external_video_url: Option<Option<String>>,
    pub is_public: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteModerationPatch {
    pub is_pinned: Option<bool>,
    pub is_featured: Option<bool>,
    pub is_locked: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesQuery {
    pub board: Option<String>,
    pub category: Option<String>,
    pub q: Option<String>,
    pub sort: Option<String>,
    pub author_id: Option<String>,
    pub activity_id: Option<String>,
    pub bookmarked: Option<bool>,
    pub page: Option<i64>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentInput {
    pub content: String,
    pub reply_to_id: Option<String>,
    pub image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityInput {
    pub name: String,
    pub date: String,
    pub location: String,
    pub participant_ids: Vec<String>,
    pub crew: Option<CrewDto>,
    pub copy_status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityPatch {
    pub name: Option<String>,
    pub date: Option<String>,
    pub location: Option<String>,
    pub copy_status: Option<String>,
    pub participant_ids: Option<Vec<String>>,
    pub crew: Option<CrewDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivitySignupInput {
    pub role: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageCardInput {
    pub label: String,
    #[serde(rename = "type")]
    pub card_type: String,
    pub capacity: String,
    pub front_image: Option<String>,
    pub owner_id: String,
    pub activity_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageCardPatch {
    pub activity_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StationGearInput {
    pub name: String,
    pub category: String,
    pub asset_code: Option<String>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberCopyStatusInput {
    pub copy_status: String,
    pub role: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StationGearPatch {
    pub name: Option<String>,
    pub category: Option<String>,
    pub asset_code: Option<String>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GearLoanInput {
    pub gear_id: String,
    pub activity_id: Option<String>,
    pub purpose: String,
    pub due_date: String,
}

#[derive(Debug, Deserialize)]
pub struct RolePatch {
    pub role: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalPatch {
    pub approval_status: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordInput {
    pub new_password: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminMemberPatch {
    pub name: Option<String>,
    pub student_id: Option<String>,
    pub cohort: Option<i64>,
    pub direction: Option<String>,
    pub bio: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminYunoPassCreateUserInput {
    pub email: String,
    pub nickname: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub email_verified: Option<bool>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub bind_member_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminYunoPassUserPatch {
    pub email: Option<String>,
    pub username: Option<String>,
    pub nickname: Option<String>,
    pub password: Option<String>,
    pub email_verified: Option<bool>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationSettingsPatch {
    pub mode: String,
    pub invite_code: Option<String>,
    #[serde(default)]
    pub invite_codes: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct PermissionIdsInput {
    #[serde(rename = "permissionIds")]
    pub permission_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct EquipmentCatalogInput {
    pub brands: Vec<EquipmentBrand>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarouselPatch {
    pub image: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub link: Option<String>,
    pub online: Option<bool>,
    pub order: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CarouselOrderInput {
    pub ids: Vec<String>,
}

pub fn parse_string_array(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

pub fn member_from_row(row: MemberRow, student_id: String) -> MemberDto {
    MemberDto {
        id: row.id,
        name: row.name,
        nickname: row.nickname,
        student_id,
        avatar: row.avatar_url,
        banner: row.banner_url,
        cohort: row.cohort,
        direction: row.direction,
        role: row.role,
        is_registered: row.is_registered != 0,
        approval_status: row.approval_status,
        staff_application_status: row.staff_application_status,
        profile_reviewed: row.profile_reviewed != 0,
        bio: row.bio,
        equipment_model_ids: parse_string_array(&row.equipment_model_ids),
        created_at: row.created_at,
        yunopass_id: row.yunopass_id,
        yunopass_uid: row.yunopass_uid,
        email: row.email,
        email_verified: row.email_verified != 0,
    }
}
