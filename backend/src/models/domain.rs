use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MemberDto {
    pub id: String,
    pub name: String,
    pub student_id: String,
    pub avatar: Option<String>,
    pub banner: Option<String>,
    pub cohort: i64,
    pub direction: String,
    pub role: String,
    pub is_registered: bool,
    pub approval_status: String,
    pub bio: String,
    pub equipment_model_ids: Vec<String>,
    pub created_at: String,
    pub yunopass_id: Option<String>,
    pub yunopass_uid: Option<i64>,
    pub email: Option<String>,
    pub email_verified: bool,
}

#[derive(Debug, sqlx::FromRow)]
pub struct MemberRow {
    pub id: String,
    pub student_id: Option<String>,
    pub name: String,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub cohort: i64,
    pub direction: String,
    pub role: String,
    pub is_registered: i64,
    pub approval_status: String,
    pub bio: String,
    pub equipment_model_ids: String,
    pub created_at: String,
    pub yunopass_id: Option<String>,
    pub yunopass_uid: Option<i64>,
    pub email: Option<String>,
    pub email_verified: i64,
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

#[derive(Debug, sqlx::FromRow)]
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
    pub view_count: i64,
    pub activity_id: Option<String>,
    pub external_video_url: Option<String>,
    pub like_count: i64,
    pub comment_count: i64,
}

#[derive(Debug, sqlx::FromRow)]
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
    pub view_count: i64,
    pub activity_id: Option<String>,
    pub external_video_url: Option<String>,
}

#[derive(Debug, sqlx::FromRow)]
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

#[derive(Debug, sqlx::FromRow)]
pub struct NotificationRow {
    pub id: String,
    pub recipient_id: String,
    pub actor_id: String,
    #[sqlx(rename = "type")]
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

#[derive(Debug, sqlx::FromRow)]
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

#[derive(Debug, sqlx::FromRow)]
pub struct CrewRow {
    pub activity_id: String,
    pub member_id: String,
    pub role: String,
    pub copy_status: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ParticipantRow {
    pub activity_id: String,
    pub member_id: String,
    pub copy_status: String,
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

#[derive(Debug, sqlx::FromRow)]
pub struct StorageCardRow {
    pub id: String,
    pub owner_id: String,
    pub label: String,
    #[sqlx(rename = "type")]
    pub card_type: String,
    pub capacity: String,
    pub front_image_url: Option<String>,
    #[allow(dead_code)]
    pub activity_id: Option<String>,
    pub created_at: String,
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

#[derive(Debug, sqlx::FromRow)]
pub struct StationGearRow {
    pub id: String,
    pub name: String,
    pub category: String,
    pub asset_code: String,
    pub status: String,
    pub notes: String,
    pub created_at: String,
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

#[derive(Debug, sqlx::FromRow)]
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

#[derive(Debug, Serialize, Clone)]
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

#[derive(Debug, sqlx::FromRow)]
pub struct CarouselRow {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub image_url: String,
    pub link: String,
    pub online: i64,
    #[sqlx(rename = "order")]
    pub sort_order: i64,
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
    pub student_id: Option<String>,
    pub name: Option<String>,
    pub cohort: Option<i64>,
    pub position: Option<String>,
    pub invite_code: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YunoPassSyncEmailInput {
    pub token: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapDto {
    pub schema_version: i64,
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
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistrationSettingsPatch {
    pub mode: String,
    pub invite_code: Option<String>,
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
        student_id,
        avatar: row.avatar_url,
        banner: row.banner_url,
        cohort: row.cohort,
        direction: row.direction,
        role: row.role,
        is_registered: row.is_registered != 0,
        approval_status: row.approval_status,
        bio: row.bio,
        equipment_model_ids: parse_string_array(&row.equipment_model_ids),
        created_at: row.created_at,
        yunopass_id: row.yunopass_id,
        yunopass_uid: row.yunopass_uid,
        email: row.email,
        email_verified: row.email_verified != 0,
    }
}
