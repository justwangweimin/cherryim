use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 隐私保险箱状态：Argon2id salt/params、服务端校验值与失败退避锁定计数
        manager
            .create_table(
                Table::create()
                    .table(PrivacyVaultState::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(PrivacyVaultState::Uid).string().not_null())
                    .col(
                        ColumnDef::new(PrivacyVaultState::StateJson)
                            .text()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PrivacyVaultState::AuthVerifier)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PrivacyVaultState::Failures)
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PrivacyVaultState::LockedUntilMs)
                            .big_integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(PrivacyVaultState::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .primary_key(Index::create().col(PrivacyVaultState::Uid).primary())
                    .to_owned(),
            )
            .await?;

        // 保险箱本地密文记录（独立加密库语义，密文由隐私密码 KEK 保护）
        manager
            .create_table(
                Table::create()
                    .table(PrivacyVaultRecord::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(PrivacyVaultRecord::Uid).string().not_null())
                    .col(
                        ColumnDef::new(PrivacyVaultRecord::RecordType)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PrivacyVaultRecord::RecordId)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PrivacyVaultRecord::PayloadJson)
                            .text()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PrivacyVaultRecord::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(PrivacyVaultRecord::Uid)
                            .col(PrivacyVaultRecord::RecordType)
                            .col(PrivacyVaultRecord::RecordId)
                            .primary(),
                    )
                    .to_owned(),
            )
            .await?;

        // 隐私会话登记表：普通列表/搜索/通知按此表过滤，解锁后可见
        manager
            .create_table(
                Table::create()
                    .table(PrivacySession::Table)
                    .if_not_exists()
                    .col(ColumnDef::new(PrivacySession::Uid).string().not_null())
                    .col(ColumnDef::new(PrivacySession::RoomId).string().not_null())
                    .col(ColumnDef::new(PrivacySession::AliasEnc).text().null())
                    .col(
                        ColumnDef::new(PrivacySession::CreatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .primary_key(
                        Index::create()
                            .col(PrivacySession::Uid)
                            .col(PrivacySession::RoomId)
                            .primary(),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(PrivacySession::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(PrivacyVaultRecord::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(PrivacyVaultState::Table).to_owned())
            .await?;
        Ok(())
    }
}

#[derive(DeriveIden)]
enum PrivacyVaultState {
    Table,
    Uid,
    StateJson,
    AuthVerifier,
    Failures,
    LockedUntilMs,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum PrivacyVaultRecord {
    Table,
    Uid,
    RecordType,
    RecordId,
    PayloadJson,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum PrivacySession {
    Table,
    Uid,
    RoomId,
    AliasEnc,
    CreatedAt,
}
