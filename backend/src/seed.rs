use std::sync::OnceLock;

use chrono::Utc;
use serde::Deserialize;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::{
    auth::hash_password,
    config::AdminConfig,
    models::{EquipmentBrand, PermissionDefinition, RoleDefinition},
};

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SeedMember {
    id: String,
    name: String,
    avatar: Option<String>,
    cohort: i64,
    direction: String,
    role: String,
    bio: String,
    equipment_model_ids: Vec<String>,
    created_at: String,
}

#[derive(Debug, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct SeedCrew {
    photography: Vec<String>,
    videography: Vec<String>,
    drone: Vec<String>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SeedActivity {
    id: String,
    name: String,
    date: String,
    location: String,
    copy_status: String,
    crew: SeedCrew,
    history_card_count: Option<i64>,
    created_at: String,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SeedCarousel {
    id: String,
    image: String,
    title: String,
    summary: String,
    link: String,
    online: bool,
    order: i64,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SeedData {
    members: Vec<SeedMember>,
    activities: Vec<SeedActivity>,
    carousel: Vec<SeedCarousel>,
    roles: Vec<RoleDefinition>,
    permissions: Vec<PermissionDefinition>,
    role_permissions: std::collections::HashMap<String, Vec<String>>,
}

fn seed_data() -> &'static SeedData {
    static DATA: OnceLock<SeedData> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../seed/seed.json")).expect("valid seed.json")
    })
}

fn equipment_catalog() -> &'static Vec<EquipmentBrand> {
    static DATA: OnceLock<Vec<EquipmentBrand>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../seed/equipment.json"))
            .expect("valid equipment.json")
    })
}

pub fn roles() -> Vec<RoleDefinition> {
    seed_data().roles.clone()
}

pub fn permissions() -> Vec<PermissionDefinition> {
    seed_data().permissions.clone()
}

pub fn default_equipment() -> Vec<EquipmentBrand> {
    equipment_catalog().clone()
}

pub fn default_role_permissions() -> std::collections::HashMap<String, Vec<String>> {
    seed_data().role_permissions.clone()
}

pub async fn ensure_seed(pool: &SqlitePool) -> anyhow::Result<()> {
    let data = seed_data();
    let member_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM members")
        .fetch_one(pool)
        .await?;
    if member_count == 0 {
        let mut transaction = pool.begin_with("BEGIN IMMEDIATE").await?;
        for member in &data.members {
            let equipment = serde_json::to_string(&member.equipment_model_ids)?;
            sqlx::query(
                "INSERT OR IGNORE INTO members
                 (id, student_id, name, password_hash, avatar_url, cohort, direction, role, is_registered, bio, equipment_model_ids, created_at)
                 VALUES (?, NULL, ?, NULL, ?, ?, ?, ?, 0, ?, ?, ?)",
            )
            .bind(&member.id)
            .bind(&member.name)
            .bind(&member.avatar)
            .bind(member.cohort)
            .bind(&member.direction)
            .bind(&member.role)
            .bind(&member.bio)
            .bind(equipment)
            .bind(&member.created_at)
            .execute(&mut *transaction)
            .await?;
        }
        for activity in &data.activities {
            sqlx::query(
                "INSERT OR IGNORE INTO activities
                 (id, name, date, location, copy_status, history_card_count, created_by, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, 'm23', ?)",
            )
            .bind(&activity.id)
            .bind(&activity.name)
            .bind(&activity.date)
            .bind(&activity.location)
            .bind(&activity.copy_status)
            .bind(activity.history_card_count)
            .bind(&activity.created_at)
            .execute(&mut *transaction)
            .await?;
            for member_id in &activity.crew.photography {
                sqlx::query(
                    "INSERT OR IGNORE INTO activity_crew (activity_id, member_id, role) VALUES (?, ?, 'photography')",
                )
                .bind(&activity.id)
                .bind(member_id)
                .execute(&mut *transaction)
                .await?;
            }
            for member_id in &activity.crew.videography {
                sqlx::query(
                    "INSERT OR IGNORE INTO activity_crew (activity_id, member_id, role) VALUES (?, ?, 'videography')",
                )
                .bind(&activity.id)
                .bind(member_id)
                .execute(&mut *transaction)
                .await?;
            }
            for member_id in &activity.crew.drone {
                sqlx::query(
                    "INSERT OR IGNORE INTO activity_crew (activity_id, member_id, role) VALUES (?, ?, 'drone')",
                )
                .bind(&activity.id)
                .bind(member_id)
                .execute(&mut *transaction)
                .await?;
            }
        }
        transaction.commit().await?;
    }

    let carousel_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM carousel_slides")
        .fetch_one(pool)
        .await?;
    if carousel_count == 0 {
        for slide in &data.carousel {
            sqlx::query(
                "INSERT OR IGNORE INTO carousel_slides
                 (id, title, summary, image_url, link, online, \"order\", created_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&slide.id)
            .bind(&slide.title)
            .bind(&slide.summary)
            .bind(&slide.image)
            .bind(&slide.link)
            .bind(if slide.online { 1 } else { 0 })
            .bind(slide.order)
            .bind(Utc::now().to_rfc3339())
            .execute(pool)
            .await?;
        }
    }

    for (role, permission_ids) in &data.role_permissions {
        sqlx::query("INSERT OR IGNORE INTO role_permissions (role, permission_ids) VALUES (?, ?)")
            .bind(role)
            .bind(serde_json::to_string(permission_ids)?)
            .execute(pool)
            .await?;
    }

    let equipment_exists: Option<(String,)> =
        sqlx::query_as("SELECT value FROM site_settings WHERE key = 'equipment_catalog'")
            .fetch_optional(pool)
            .await?;
    if equipment_exists.is_none() {
        sqlx::query("INSERT INTO site_settings (key, value, updated_at) VALUES ('equipment_catalog', ?, ?)")
            .bind(serde_json::to_string(equipment_catalog())?)
            .bind(Utc::now().to_rfc3339())
            .execute(pool)
            .await?;
    }

    let reg_mode_exists: Option<(String,)> =
        sqlx::query_as("SELECT value FROM site_settings WHERE key = 'registration_mode'")
            .fetch_optional(pool)
            .await?;
    if reg_mode_exists.is_none() {
        sqlx::query("INSERT INTO site_settings (key, value, updated_at) VALUES ('registration_mode', 'open', ?)")
            .bind(Utc::now().to_rfc3339())
            .execute(pool)
            .await?;
    }

    let reg_code_exists: Option<(String,)> =
        sqlx::query_as("SELECT value FROM site_settings WHERE key = 'registration_invite_code'")
            .fetch_optional(pool)
            .await?;
    if reg_code_exists.is_none() {
        sqlx::query("INSERT INTO site_settings (key, value, updated_at) VALUES ('registration_invite_code', 'YMTV2026', ?)")
            .bind(Utc::now().to_rfc3339())
            .execute(pool)
            .await?;
    }

    let gear_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM station_gear")
        .fetch_one(pool)
        .await?;
    if gear_count == 0 {
        let now = Utc::now().to_rfc3339();
        let defaults = [
            ("gear-cam-01", "Sony FX30 电影机套机", "摄像机", "YMTV-CAM-01", "配 18-105mm F4 电动变焦镜头与双电"),
            ("gear-mic-01", "DJI Mic 2 无线领夹麦（一拖二）", "收音设备", "YMTV-MIC-01", "含充电盒与防风毛套，适合校园采访"),
            ("gear-gimbal-01", "DJI RS 4 稳定器", "稳定器", "YMTV-GMB-01", "含手提转接手柄与快装板"),
            ("gear-tripod-01", "曼富图液压云台摄像三脚架", "辅助支架", "YMTV-TRI-01", "适合四阶报告厅固定机位录播"),
            ("gear-drone-01", "DJI Air 3 畅飞套装", "航拍无人机", "YMTV-DRN-01", "需航拍飞手资质并提前向指导老师报备")
        ];
        for (id, name, category, code, notes) in defaults {
            sqlx::query(
                "INSERT OR IGNORE INTO station_gear (id, name, category, asset_code, status, notes, created_at)
                 VALUES (?, ?, ?, ?, 'available', ?, ?)",
            )
            .bind(id)
            .bind(name)
            .bind(category)
            .bind(code)
            .bind(notes)
            .bind(&now)
            .execute(pool)
            .await?;
        }
    }

    Ok(())
}

pub async fn sync_admin(pool: &SqlitePool, admin: &AdminConfig) -> anyhow::Result<()> {
    let student_id = admin.student_id.trim();
    let name = admin.name.trim();
    if admin.password.len() < 6 {
        tracing::warn!("配置中的 admin.password 少于 6 位，跳过管理员同步");
        return Ok(());
    }
    if student_id.len() != 7 || !student_id.chars().all(|ch| ch.is_ascii_digit()) {
        tracing::warn!("配置中的 admin.student_id 必须是 7 位数字，跳过管理员同步");
        return Ok(());
    }
    if name.is_empty() {
        tracing::warn!("配置中的 admin.name 不能为空，跳过管理员同步");
        return Ok(());
    }
    let password_hash = hash_password(&admin.password)
        .map_err(|error| anyhow::anyhow!(error.to_string()))?;
    let existing: Option<(String,)> =
        sqlx::query_as("SELECT id FROM members WHERE student_id = ?")
            .bind(student_id)
            .fetch_optional(pool)
            .await?;
    if let Some((id,)) = existing {
        sqlx::query(
            "UPDATE members
             SET name = ?, password_hash = ?, role = 'super_admin', is_registered = 1
             WHERE id = ?",
        )
        .bind(name)
        .bind(password_hash)
        .bind(id)
        .execute(pool)
        .await?;
        tracing::info!(student_id = %student_id, "已按配置文件同步管理员账号");
        return Ok(());
    }
    let admins: Vec<(String,)> = sqlx::query_as(
        "SELECT id FROM members WHERE role = 'super_admin' AND is_registered = 1",
    )
    .fetch_all(pool)
    .await?;
    if admins.len() == 1 {
        sqlx::query(
            "UPDATE members
             SET student_id = ?, name = ?, password_hash = ?, role = 'super_admin', is_registered = 1
             WHERE id = ?",
        )
        .bind(student_id)
        .bind(name)
        .bind(password_hash)
        .bind(&admins[0].0)
        .execute(pool)
        .await?;
        tracing::info!(student_id = %student_id, "已按配置文件更新唯一管理员账号");
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO members
         (id, student_id, name, password_hash, avatar_url, cohort, direction, role, is_registered, bio, equipment_model_ids, created_at)
         VALUES (?, ?, ?, ?, NULL, 2001, '指导教师', 'super_admin', 1, ?, '[]', ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(student_id)
    .bind(name)
    .bind(password_hash)
    .bind("负责电视台日常运营、内容审核与设备管理。")
    .bind(Utc::now().to_rfc3339())
    .execute(pool)
    .await?;
    tracing::info!(student_id = %student_id, "已按配置文件创建超级管理员");
    Ok(())
}
