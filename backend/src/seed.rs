use std::sync::OnceLock;

use chrono::Utc;
use rusqlite::{params, TransactionBehavior};
use serde::Deserialize;

use crate::{
    db::SqliteDb,
    models::{CarouselSlideDto, EquipmentBrand, PermissionDefinition, RoleDefinition},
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
struct SeedData {
    members: Vec<SeedMember>,
    activities: Vec<SeedActivity>,
    carousel: Vec<CarouselSlideDto>,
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

pub fn default_carousel() -> Vec<CarouselSlideDto> {
    seed_data().carousel.clone()
}

pub fn default_role_permissions() -> std::collections::HashMap<String, Vec<String>> {
    seed_data().role_permissions.clone()
}

pub fn ensure_seed(pool: &SqliteDb) -> anyhow::Result<()> {
    let data = seed_data();
    let mut conn = pool.lock();
    let member_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM members", [], |row| row.get(0))?;
    if member_count == 0 {
        let transaction = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for member in &data.members {
            let equipment = serde_json::to_string(&member.equipment_model_ids)?;
            transaction.execute(
                "INSERT OR IGNORE INTO members
                 (id, student_id, name, password_hash, avatar_url, cohort, direction, role, is_registered, bio, equipment_model_ids, created_at)
                 VALUES (?, NULL, ?, NULL, ?, ?, ?, ?, 0, ?, ?, ?)",
                params![
                    &member.id,
                    &member.name,
                    &member.avatar,
                    member.cohort,
                    &member.direction,
                    &member.role,
                    &member.bio,
                    equipment,
                    &member.created_at,
                ],
            )?;
        }
        for activity in &data.activities {
            transaction.execute(
                "INSERT OR IGNORE INTO activities
                 (id, name, date, location, copy_status, history_card_count, created_by, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, 'm23', ?)",
                params![
                    &activity.id,
                    &activity.name,
                    &activity.date,
                    &activity.location,
                    &activity.copy_status,
                    activity.history_card_count,
                    &activity.created_at,
                ],
            )?;
            for member_id in &activity.crew.photography {
                transaction.execute(
                    "INSERT OR IGNORE INTO activity_crew (activity_id, member_id, role) VALUES (?, ?, 'photography')",
                    params![&activity.id, member_id],
                )?;
            }
            for member_id in &activity.crew.videography {
                transaction.execute(
                    "INSERT OR IGNORE INTO activity_crew (activity_id, member_id, role) VALUES (?, ?, 'videography')",
                    params![&activity.id, member_id],
                )?;
            }
            for member_id in &activity.crew.drone {
                transaction.execute(
                    "INSERT OR IGNORE INTO activity_crew (activity_id, member_id, role) VALUES (?, ?, 'drone')",
                    params![&activity.id, member_id],
                )?;
            }
        }
        transaction.commit()?;
    }

    // 轮播图、角色权限、注册模式、邀请码、论坛板块/标签与设备目录已统一迁移至 config.yaml

    let gear_count: i64 =
        conn.query_row("SELECT COUNT(*) FROM station_gear", [], |row| row.get(0))?;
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
            conn.execute(
                "INSERT OR IGNORE INTO station_gear (id, name, category, asset_code, status, notes, created_at)
                 VALUES (?, ?, ?, ?, 'available', ?, ?)",
                params![id, name, category, code, notes, &now],
            )?;
        }
    }

    Ok(())
}
