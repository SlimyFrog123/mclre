use crate::{
    Decode, Encode, ProtocolError, read_string, read_uuid, read_varint, write_string, write_uuid,
    write_varint,
};
use bytes::{Buf, BufMut, BytesMut};
use uuid::Uuid;

/// Play state packet IDs.
///
/// This module contains packet IDs and structures for the play state.
/// Packet structures are protocol definitions and are largely self-documenting.
#[allow(missing_docs)]
pub mod packet_id {
    // Client -> Server
    pub const TELEPORT_CONFIRM: u8 = 0x00;
    pub const CHAT_MESSAGE: u8 = 0x01;
    pub const CLIENT_COMMAND: u8 = 0x02;
    pub const CLIENT_INFORMATION: u8 = 0x03;
    pub const PING: u8 = 0x04;
    pub const BLOCK_DIG: u8 = 0x05;
    pub const PLAYER_ACTION: u8 = 0x06;
    pub const PLAYER_POSITION: u8 = 0x07;
    pub const PLAYER_POSITION_AND_LOOK: u8 = 0x08;
    pub const PLAYER_LOOK: u8 = 0x09;
    pub const VEHICLE_MOVE: u8 = 0x0A;
    pub const STEER_BOAT: u8 = 0x0B;
    pub const PLAYER_ABILITIES: u8 = 0x0C;
    pub const PLAYER_DIGGING: u8 = 0x0D;
    pub const PLAYER_BLOCK_PLACEMENT: u8 = 0x0E;
    pub const HELD_ITEM_CHANGE: u8 = 0x0F;
    pub const CREATIVE_INVENTORY_ACTION: u8 = 0x10;
    pub const SWING_ARM: u8 = 0x11;
    pub const PLAYER_COMMAND: u8 = 0x12;
    pub const RESOURCE_PACK_STATUS: u8 = 0x13;
    pub const SET_CREATIVE_SLOT: u8 = 0x14;
    pub const PLAYER_INTERACTION: u8 = 0x15;

    // Server -> Client
    pub const SPAWN_ENTITY: u8 = 0x00;
    pub const SPAWN_PLAYER: u8 = 0x01;
    pub const SPAWN_LIVING_ENTITY: u8 = 0x02;
    pub const SPAWN_PROJECTILE: u8 = 0x03;
    pub const SPAWN_EXPERIENCE_ORB: u8 = 0x04;
    pub const ENTITY_ANIMATION: u8 = 0x05;
    pub const ENTITY_STATUS: u8 = 0x06;
    pub const ENTITY_RELATIVE_MOVE: u8 = 0x07;
    pub const ENTITY_LOOK: u8 = 0x08;
    pub const ENTITY_LOOK_AND_RELATIVE_MOVE: u8 = 0x09;
    pub const ENTITY_TELEPORT: u8 = 0x0A;
    pub const ENTITY_HEAD_ROTATION: u8 = 0x0B;
    pub const ENTITY_METADATA: u8 = 0x0C;
    pub const ATTACH_ENTITY: u8 = 0x0D;
    pub const ENTITY_VELOCITY: u8 = 0x0E;
    pub const ENTITY_EQUIPMENT: u8 = 0x0F;
    pub const SET_EXPERIENCE: u8 = 0x10;
    pub const UPDATE_HEALTH: u8 = 0x11;
    pub const RESPAWN: u8 = 0x12;
    pub const ENTITY_EFFECT: u8 = 0x13;
    pub const REMOVE_ENTITY_EFFECT: u8 = 0x14;
    pub const SET_RESPAWN_SCREEN: u8 = 0x15;
    pub const PLAYER_INFO: u8 = 0x16;
    pub const SYNC_PLAYER_POSITION: u8 = 0x17;
    pub const ENTITY_SOUND_EFFECT: u8 = 0x18;
    pub const SOUND_EFFECT: u8 = 0x19;
    pub const STOP_SOUND: u8 = 0x1A;
    pub const WORLD_EVENT: u8 = 0x1B;
    pub const EXPLOSION: u8 = 0x1C;
    pub const UNLOAD_CHUNK: u8 = 0x1D;
    pub const CHANGE_GAME_STATE: u8 = 0x1E;
    pub const KEEP_ALIVE: u8 = 0x1F;
    pub const CHUNK_DATA: u8 = 0x20;
    pub const EFFECT: u8 = 0x21;
    pub const PARTICLE: u8 = 0x22;
    pub const JOIN_GAME: u8 = 0x23;
    pub const MAP_DATA: u8 = 0x24;
    pub const ENTITY_PROPERTIES: u8 = 0x25;
    pub const PLAYER_LIST_ITEM: u8 = 0x26;
    pub const ENTITY_NBT_QUERY_RESPONSE: u8 = 0x27;
    pub const INVENTORY_CONTENT: u8 = 0x28;
    pub const INVENTORY_SLOT: u8 = 0x29;
    pub const OPEN_SCREEN: u8 = 0x2A;
    pub const SET_SLOT: u8 = 0x2B;
    pub const SET_CONTAINER_CONTENT: u8 = 0x2C;
    pub const MERCHANT_OFFERS: u8 = 0x2D;
    pub const UPDATE_ATTRIBUTES: u8 = 0x2E;
    pub const UPDATE_RECIPES: u8 = 0x2F;
    pub const UPDATE_TAGS: u8 = 0x30;
}

/// Keep Alive packet (both directions).
#[derive(Debug, Clone, PartialEq)]
pub struct KeepAlive {
    pub id: i64,
}

impl crate::Encode for KeepAlive {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i64(self.id);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for KeepAlive {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 8 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let id = buf.get_i64();
        Ok(Self { id })
    }
}

/// Chat Message packet (client -> server).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub message: String,
}

impl crate::Encode for ChatMessage {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        crate::write_string(buf, &self.message);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for ChatMessage {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let message = crate::read_string(buf)?;
        Ok(Self { message })
    }
}

/// Player Position packet (client -> server).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub on_ground: bool,
}

impl crate::Encode for PlayerPosition {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_u8(self.on_ground as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for PlayerPosition {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 25 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();
        let on_ground = buf.get_u8() != 0;
        Ok(Self { x, y, z, on_ground })
    }
}

/// Player Position and Look packet (client -> server).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPositionAndLook {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
}

impl crate::Encode for PlayerPositionAndLook {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_f32(self.yaw);
        buf.put_f32(self.pitch);
        buf.put_u8(self.on_ground as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for PlayerPositionAndLook {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 33 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();
        let yaw = buf.get_f32();
        let pitch = buf.get_f32();
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            x,
            y,
            z,
            yaw,
            pitch,
            on_ground,
        })
    }
}

/// Player Look packet (client -> server).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerLook {
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
}

impl crate::Encode for PlayerLook {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_f32(self.yaw);
        buf.put_f32(self.pitch);
        buf.put_u8(self.on_ground as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for PlayerLook {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 9 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let yaw = buf.get_f32();
        let pitch = buf.get_f32();
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            yaw,
            pitch,
            on_ground,
        })
    }
}

/// Player Digging packet (client -> server).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerDigging {
    pub status: DigStatus,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub face: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DigStatus {
    StartedDigging = 0,
    CancelledDigging = 1,
    FinishedDigging = 2,
    DropItemStack = 3,
    DropItem = 4,
    ShootArrow = 5,
    SwapItemInHand = 6,
}

impl crate::Encode for PlayerDigging {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_u8(self.status as u8);
        buf.put_i32(self.x);
        buf.put_i32(self.y);
        buf.put_i32(self.z);
        buf.put_u8(self.face);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for PlayerDigging {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 14 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let status = match buf.get_u8() {
            0 => DigStatus::StartedDigging,
            1 => DigStatus::CancelledDigging,
            2 => DigStatus::FinishedDigging,
            3 => DigStatus::DropItemStack,
            4 => DigStatus::DropItem,
            5 => DigStatus::ShootArrow,
            6 => DigStatus::SwapItemInHand,
            _ => {
                return Err(crate::ProtocolError::DecodeFailed(
                    "invalid dig status".into(),
                ));
            }
        };
        let x = buf.get_i32();
        let y = buf.get_i32();
        let z = buf.get_i32();
        let face = buf.get_u8();
        Ok(Self {
            status,
            x,
            y,
            z,
            face,
        })
    }
}

/// Player Block Placement packet (client -> server).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerBlockPlacement {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub face: u8,
    pub hand: Hand,
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub cursor_z: f32,
    pub inside_block: bool,
    pub sequence: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Hand {
    MainHand = 0,
    OffHand = 1,
}

impl crate::Encode for PlayerBlockPlacement {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.x);
        buf.put_i32(self.y);
        buf.put_i32(self.z);
        buf.put_u8(self.face);
        buf.put_u8(self.hand as u8);
        buf.put_f32(self.cursor_x);
        buf.put_f32(self.cursor_y);
        buf.put_f32(self.cursor_z);
        buf.put_u8(self.inside_block as u8);
        buf.put_u32(self.sequence);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for PlayerBlockPlacement {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 30 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let x = buf.get_i32();
        let y = buf.get_i32();
        let z = buf.get_i32();
        let face = buf.get_u8();
        let hand = match buf.get_u8() {
            0 => Hand::MainHand,
            1 => Hand::OffHand,
            _ => return Err(crate::ProtocolError::DecodeFailed("invalid hand".into())),
        };
        let cursor_x = buf.get_f32();
        let cursor_y = buf.get_f32();
        let cursor_z = buf.get_f32();
        let inside_block = buf.get_u8() != 0;
        let sequence = buf.get_u32();
        Ok(Self {
            x,
            y,
            z,
            face,
            hand,
            cursor_x,
            cursor_y,
            cursor_z,
            inside_block,
            sequence,
        })
    }
}

/// Held Item Change packet (client -> server).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldItemChange {
    pub slot: u16,
}

impl crate::Encode for HeldItemChange {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_u16(self.slot);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for HeldItemChange {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 2 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let slot = buf.get_u16();
        Ok(Self { slot })
    }
}

/// Join Game packet (server -> client).
#[derive(Debug, Clone, PartialEq)]
pub struct JoinGame {
    pub entity_id: i32,
    pub is_hardcore: bool,
    pub dimension: Dimension,
    pub difficulty: Difficulty,
    pub max_players: u8,
    pub level_type: String,
    pub reduced_debug_info: bool,
    pub enable_respawn_screen: bool,
    pub is_debug: bool,
    pub is_flat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Dimension {
    Overworld = 0,
    TheNether = -1,
    TheEnd = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Difficulty {
    Peaceful = 0,
    Easy = 1,
    Normal = 2,
    Hard = 3,
}

impl crate::Encode for JoinGame {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.entity_id);
        buf.put_u8(self.is_hardcore as u8);
        buf.put_i32(self.dimension as i32);
        buf.put_u8(self.difficulty as u8);
        buf.put_u8(self.max_players);
        crate::write_string(buf, &self.level_type);
        buf.put_u8(self.reduced_debug_info as u8);
        buf.put_u8(self.enable_respawn_screen as u8);
        buf.put_u8(self.is_debug as u8);
        buf.put_u8(self.is_flat as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for JoinGame {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        // Minimum: 4 (entity_id) + 1 (hardcore) + 4 (dimension) + 1 (difficulty) + 1 (max_players)
        // + 1 (empty string varint) + 4 (bools) = 16 bytes
        if buf.remaining() < 16 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i32();
        let is_hardcore = buf.get_u8() != 0;
        let dimension = match buf.get_i32() {
            0 => Dimension::Overworld,
            -1 => Dimension::TheNether,
            1 => Dimension::TheEnd,
            _ => {
                return Err(crate::ProtocolError::DecodeFailed(
                    "invalid dimension".into(),
                ));
            }
        };
        let difficulty = match buf.get_u8() {
            0 => Difficulty::Peaceful,
            1 => Difficulty::Easy,
            2 => Difficulty::Normal,
            3 => Difficulty::Hard,
            _ => {
                return Err(crate::ProtocolError::DecodeFailed(
                    "invalid difficulty".into(),
                ));
            }
        };
        let max_players = buf.get_u8();
        let level_type = crate::read_string(buf)?;
        let reduced_debug_info = buf.get_u8() != 0;
        let enable_respawn_screen = buf.get_u8() != 0;
        let is_debug = buf.get_u8() != 0;
        let is_flat = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            is_hardcore,
            dimension,
            difficulty,
            max_players,
            level_type,
            reduced_debug_info,
            enable_respawn_screen,
            is_debug,
            is_flat,
        })
    }
}

/// Chunk Data packet (server -> client) - simplified placeholder.
#[derive(Debug, Clone)]
pub struct ChunkData {
    pub x: i32,
    pub z: i32,
    pub data: Vec<u8>,
}

impl crate::Encode for ChunkData {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.x);
        buf.put_i32(self.z);
        crate::write_varint(buf, self.data.len() as i32);
        buf.put_slice(&self.data);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for ChunkData {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let x = buf.get_i32();
        let z = buf.get_i32();
        let len = crate::read_varint(buf)? as usize;
        if buf.remaining() < len {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let data = buf.copy_to_bytes(len).to_vec();
        Ok(Self { x, z, data })
    }
}

/// Player Info Update packet (server -> client).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInfoUpdate {
    pub action: PlayerInfoAction,
    pub players: Vec<PlayerInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PlayerInfoAction {
    AddPlayer = 0,
    UpdateGamemode = 1,
    UpdateLatency = 2,
    UpdateDisplayName = 3,
    RemovePlayer = 4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInfo {
    pub uuid: Uuid,
    pub name: String,
    pub properties: Vec<ProfileProperty>,
    pub gamemode: GameMode,
    pub latency: i32,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum GameMode {
    Survival = 0,
    Creative = 1,
    Adventure = 2,
    Spectator = 3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

impl crate::Encode for PlayerInfoUpdate {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_u8(self.action as u8);
        crate::write_varint(buf, self.players.len() as i32);
        for player in &self.players {
            crate::write_uuid(buf, player.uuid);
            crate::write_string(buf, &player.name);
            crate::write_varint(buf, player.properties.len() as i32);
            for prop in &player.properties {
                crate::write_string(buf, &prop.name);
                crate::write_string(buf, &prop.value);
                match &prop.signature {
                    Some(s) => {
                        buf.put_u8(1);
                        crate::write_string(buf, s);
                    }
                    None => buf.put_u8(0),
                }
            }
            buf.put_i32(player.gamemode as i32);
            buf.put_i32(player.latency);
            match &player.display_name {
                Some(name) => {
                    buf.put_u8(1);
                    crate::write_string(buf, name);
                }
                None => buf.put_u8(0),
            }
        }
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for PlayerInfoUpdate {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let action = match buf.get_u8() {
            0 => PlayerInfoAction::AddPlayer,
            1 => PlayerInfoAction::UpdateGamemode,
            2 => PlayerInfoAction::UpdateLatency,
            3 => PlayerInfoAction::UpdateDisplayName,
            4 => PlayerInfoAction::RemovePlayer,
            _ => {
                return Err(crate::ProtocolError::DecodeFailed(
                    "invalid player info action".into(),
                ));
            }
        };
        let count = crate::read_varint(buf)? as usize;
        let mut players = Vec::with_capacity(count);
        for _ in 0..count {
            let uuid = crate::read_uuid(buf)?;
            let name = crate::read_string(buf)?;
            let prop_count = crate::read_varint(buf)? as usize;
            let mut properties = Vec::with_capacity(prop_count);
            for _ in 0..prop_count {
                let name = crate::read_string(buf)?;
                let value = crate::read_string(buf)?;
                let has_sig = buf.get_u8() != 0;
                let signature = if has_sig {
                    Some(crate::read_string(buf)?)
                } else {
                    None
                };
                properties.push(ProfileProperty {
                    name,
                    value,
                    signature,
                });
            }
            let gamemode = match buf.get_i32() {
                0 => GameMode::Survival,
                1 => GameMode::Creative,
                2 => GameMode::Adventure,
                3 => GameMode::Spectator,
                _ => {
                    return Err(crate::ProtocolError::DecodeFailed(
                        "invalid gamemode".into(),
                    ));
                }
            };
            let latency = buf.get_i32();
            let has_display = buf.get_u8() != 0;
            let display_name = if has_display {
                Some(crate::read_string(buf)?)
            } else {
                None
            };
            players.push(PlayerInfo {
                uuid,
                name,
                properties,
                gamemode,
                latency,
                display_name,
            });
        }
        Ok(Self { action, players })
    }
}

/// Inventory Content packet (server -> client) - sends entire inventory content.
/// Packet ID: 0x28
#[derive(Debug, Clone, PartialEq)]
pub struct InventoryContent {
    pub window_id: u8,
    pub state_id: u16,
    pub slots: Vec<ItemStack>,
    pub carried_item: ItemStack,
}

impl crate::Encode for InventoryContent {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_u8(self.window_id);
        buf.put_u16(self.state_id);
        crate::write_varint(buf, self.slots.len() as i32);
        for slot in &self.slots {
            slot.encode(buf)?;
        }
        self.carried_item.encode(buf)?;
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for InventoryContent {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let window_id = buf.get_u8();
        let state_id = buf.get_u16();
        let count = crate::read_varint(buf)? as usize;
        let mut slots = Vec::with_capacity(count);
        for _ in 0..count {
            slots.push(ItemStack::decode(buf)?);
        }
        let carried_item = ItemStack::decode(buf)?;
        Ok(Self {
            window_id,
            state_id,
            slots,
            carried_item,
        })
    }
}

/// Inventory Slot packet (server -> client) - updates a single slot.
/// Packet ID: 0x29
#[derive(Debug, Clone, PartialEq)]
pub struct InventorySlot {
    pub window_id: u8,
    pub state_id: u16,
    pub slot: i16,
    pub item: ItemStack,
}

impl crate::Encode for InventorySlot {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_u8(self.window_id);
        buf.put_u16(self.state_id);
        buf.put_i16(self.slot);
        self.item.encode(buf)?;
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for InventorySlot {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let window_id = buf.get_u8();
        let state_id = buf.get_u16();
        let slot = buf.get_i16();
        let item = ItemStack::decode(buf)?;
        Ok(Self {
            window_id,
            state_id,
            slot,
            item,
        })
    }
}

/// Open Screen packet (server -> client) - opens a container screen.
/// Packet ID: 0x2A
#[derive(Debug, Clone, PartialEq)]
pub struct OpenScreen {
    pub window_id: u8,
    pub screen_type: i32,
    pub window_title: String,
    pub slot_count: u8,
    pub entity_id: i32, // For entity inventories (horses, etc.)
}

impl crate::Encode for OpenScreen {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_u8(self.window_id);
        buf.put_i32(self.screen_type);
        crate::write_string(buf, &self.window_title);
        buf.put_u8(self.slot_count);
        buf.put_i32(self.entity_id);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for OpenScreen {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let window_id = buf.get_u8();
        let screen_type = buf.get_i32();
        let window_title = crate::read_string(buf)?;
        let slot_count = buf.get_u8();
        let entity_id = buf.get_i32();
        Ok(Self {
            window_id,
            screen_type,
            window_title,
            slot_count,
            entity_id,
        })
    }
}

/// Set Slot packet (server -> client) - sets a slot in a container.
/// Packet ID: 0x2B
#[derive(Debug, Clone, PartialEq)]
pub struct SetSlot {
    pub window_id: u8,
    pub state_id: u16,
    pub slot: i16,
    pub item: ItemStack,
}

impl crate::Encode for SetSlot {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_u8(self.window_id);
        buf.put_u16(self.state_id);
        buf.put_i16(self.slot);
        self.item.encode(buf)?;
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for SetSlot {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let window_id = buf.get_u8();
        let state_id = buf.get_u16();
        let slot = buf.get_i16();
        let item = ItemStack::decode(buf)?;
        Ok(Self {
            window_id,
            state_id,
            slot,
            item,
        })
    }
}

/// Set Container Content packet (server -> client) - sets all slots in a container.
/// Packet ID: 0x2C
#[derive(Debug, Clone, PartialEq)]
pub struct SetContainerContent {
    pub window_id: u8,
    pub state_id: u16,
    pub slots: Vec<ItemStack>,
    pub carried_item: ItemStack,
}

impl crate::Encode for SetContainerContent {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_u8(self.window_id);
        buf.put_u16(self.state_id);
        crate::write_varint(buf, self.slots.len() as i32);
        for slot in &self.slots {
            slot.encode(buf)?;
        }
        self.carried_item.encode(buf)?;
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for SetContainerContent {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let window_id = buf.get_u8();
        let state_id = buf.get_u16();
        let count = crate::read_varint(buf)? as usize;
        let mut slots = Vec::with_capacity(count);
        for _ in 0..count {
            slots.push(ItemStack::decode(buf)?);
        }
        let carried_item = ItemStack::decode(buf)?;
        Ok(Self {
            window_id,
            state_id,
            slots,
            carried_item,
        })
    }
}

/// ItemStack for inventory packets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStack {
    pub item_id: i16, // -1 for empty
    pub count: u8,
    pub damage: i16,
}

impl Default for ItemStack {
    fn default() -> Self {
        Self {
            item_id: -1,
            count: 0,
            damage: 0,
        }
    }
}

impl crate::Encode for ItemStack {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        if self.item_id == -1 {
            buf.put_i16(-1);
            return Ok(());
        }
        buf.put_i16(self.item_id);
        buf.put_u8(self.count);
        buf.put_i16(self.damage);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for ItemStack {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 2 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let item_id = buf.get_i16();
        if item_id == -1 {
            return Ok(Self::default());
        }
        let count = buf.get_u8();
        let damage = buf.get_i16();
        Ok(Self {
            item_id,
            count,
            damage,
        })
    }
}

// ============================================================================
// Entity Packets (Server -> Client)
// ============================================================================

/// Spawn Entity packet (0x00 / 0x00 in LCE - AddEntityPacket).
/// LCE format for basic entities (projectiles, items, etc.): entity_id (i16), type (u8),
/// x/y/z (i32 = pos * 32), yaw/pitch (u8), velocity (i16).
/// MCLRE adds UUID and metadata for extensibility.
#[derive(Debug, Clone, PartialEq)]
pub struct SpawnEntity {
    pub entity_id: i32,
    pub entity_uuid: Uuid,
    pub entity_type: u8,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub yaw: u8,
    pub pitch: u8,
    pub head_yaw: u8,
    pub velocity_x: i16,
    pub velocity_y: i16,
    pub velocity_z: i16,
    pub metadata: EntityMetadata,
}

impl crate::Encode for SpawnEntity {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i16(self.entity_id as i16);
        crate::write_uuid(buf, self.entity_uuid);
        buf.put_u8(self.entity_type);
        buf.put_i32(self.x);
        buf.put_i32(self.y);
        buf.put_i32(self.z);
        buf.put_u8(self.yaw);
        buf.put_u8(self.pitch);
        buf.put_u8(self.head_yaw);
        buf.put_i16(self.velocity_x);
        buf.put_i16(self.velocity_y);
        buf.put_i16(self.velocity_z);
        self.metadata.encode(buf)?;
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for SpawnEntity {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 30 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i16() as i32;
        let entity_uuid = crate::read_uuid(buf)?;
        let entity_type = buf.get_u8();
        let x = buf.get_i32();
        let y = buf.get_i32();
        let z = buf.get_i32();
        let yaw = buf.get_u8();
        let pitch = buf.get_u8();
        let head_yaw = buf.get_u8();
        let velocity_x = buf.get_i16();
        let velocity_y = buf.get_i16();
        let velocity_z = buf.get_i16();
        let metadata = EntityMetadata::decode(buf)?;
        Ok(Self {
            entity_id,
            entity_uuid,
            entity_type,
            x,
            y,
            z,
            yaw,
            pitch,
            head_yaw,
            velocity_x,
            velocity_y,
            velocity_z,
            metadata,
        })
    }
}

/// Spawn Player packet (0x01 / 0x20 in LCE - AddPlayerPacket).
/// LCE format: entity_id (i16), name (string), x/y/z (i32 = pos * 32),
/// yaw/pitch (u8), carried_item (i32), xuid/OnlineXuid (PlayerUID), skin/cape IDs, privileges, head_yaw (u8).
/// MCLRE simplified: entity_id (i32), player_uuid (Uuid), x/y/z (i32), yaw/pitch/head_yaw (u8), metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct SpawnPlayer {
    pub entity_id: i32,
    pub player_uuid: Uuid,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub yaw: u8,
    pub pitch: u8,
    pub head_yaw: u8,
    pub metadata: EntityMetadata,
}

impl crate::Encode for SpawnPlayer {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i16(self.entity_id as i16);
        // LCE writes name string, we write UUID
        crate::write_uuid(buf, self.player_uuid);
        buf.put_i32(self.x);
        buf.put_i32(self.y);
        buf.put_i32(self.z);
        buf.put_u8(self.yaw);
        buf.put_u8(self.pitch);
        buf.put_u8(self.head_yaw);
        self.metadata.encode(buf)?;
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for SpawnPlayer {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 30 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i16() as i32;
        let player_uuid = crate::read_uuid(buf)?;
        let x = buf.get_i32();
        let y = buf.get_i32();
        let z = buf.get_i32();
        let yaw = buf.get_u8();
        let pitch = buf.get_u8();
        let head_yaw = buf.get_u8();
        let metadata = EntityMetadata::decode(buf)?;
        Ok(Self {
            entity_id,
            player_uuid,
            x,
            y,
            z,
            yaw,
            pitch,
            head_yaw,
            metadata,
        })
    }
}

/// Spawn Living Entity packet (0x02 / 0x24 in LCE - AddMobPacket).
/// LCE format: entity_id (i16), entity_type (u8), x/y/z (i32 = pos * 32),
/// yaw/pitch/head_yaw (u8, 0-255 = 0-360°), velocity (i16 = vel * 8000), metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct SpawnLivingEntity {
    pub entity_id: i32,
    pub entity_uuid: Uuid,
    pub entity_type: u8,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub yaw: u8,
    pub pitch: u8,
    pub head_yaw: u8,
    pub velocity_x: i16,
    pub velocity_y: i16,
    pub velocity_z: i16,
    pub metadata: EntityMetadata,
}

impl crate::Encode for SpawnLivingEntity {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i16(self.entity_id as i16);
        buf.put_u8(self.entity_type);
        buf.put_i32(self.x);
        buf.put_i32(self.y);
        buf.put_i32(self.z);
        buf.put_u8(self.yaw);
        buf.put_u8(self.pitch);
        buf.put_u8(self.head_yaw);
        buf.put_i16(self.velocity_x);
        buf.put_i16(self.velocity_y);
        buf.put_i16(self.velocity_z);
        self.metadata.encode(buf)?;
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for SpawnLivingEntity {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        // Minimum: i16 + u8 + 3*i32 + 3*u8 + 3*i16 + metadata(min 5) = 2+1+12+3+6+5 = 29 bytes
        if buf.remaining() < 29 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i16() as i32;
        let entity_type = buf.get_u8();
        let x = buf.get_i32();
        let y = buf.get_i32();
        let z = buf.get_i32();
        let yaw = buf.get_u8();
        let pitch = buf.get_u8();
        let head_yaw = buf.get_u8();
        let velocity_x = buf.get_i16();
        let velocity_y = buf.get_i16();
        let velocity_z = buf.get_i16();
        let metadata = EntityMetadata::decode(buf)?;
        Ok(Self {
            entity_id,
            entity_uuid: Uuid::nil(), // UUID not in LCE AddMobPacket
            entity_type,
            x,
            y,
            z,
            yaw,
            pitch,
            head_yaw,
            velocity_x,
            velocity_y,
            velocity_z,
            metadata,
        })
    }
}

/// Spawn Experience Orb packet (0x04).
#[derive(Debug, Clone, PartialEq)]
pub struct SpawnExperienceOrb {
    pub entity_id: i32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub count: i16,
}

impl crate::Encode for SpawnExperienceOrb {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.entity_id);
        buf.put_f64(self.x);
        buf.put_f64(self.y);
        buf.put_f64(self.z);
        buf.put_i16(self.count);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for SpawnExperienceOrb {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 28 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i32();
        let x = buf.get_f64();
        let y = buf.get_f64();
        let z = buf.get_f64();
        let count = buf.get_i16();
        Ok(Self {
            entity_id,
            x,
            y,
            z,
            count,
        })
    }
}

/// Entity Animation packet (0x05) - one-shot animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EntityAnimation {
    SwingMainHand = 0,
    TakeDamage = 1,
    LeaveBed = 2,
    SwingOffhand = 3,
    CriticalEffect = 4,
    MagicCriticalEffect = 5,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntityAnimationPacket {
    pub entity_id: i32,
    pub animation: EntityAnimation,
}

impl crate::Encode for EntityAnimationPacket {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.entity_id);
        buf.put_u8(self.animation as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityAnimationPacket {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 5 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i32();
        let animation = match buf.get_u8() {
            0 => EntityAnimation::SwingMainHand,
            1 => EntityAnimation::TakeDamage,
            2 => EntityAnimation::LeaveBed,
            3 => EntityAnimation::SwingOffhand,
            4 => EntityAnimation::CriticalEffect,
            5 => EntityAnimation::MagicCriticalEffect,
            _ => {
                return Err(crate::ProtocolError::DecodeFailed(
                    "invalid entity animation".into(),
                ));
            }
        };
        Ok(Self {
            entity_id,
            animation,
        })
    }
}

/// Entity Animation State packet (0x2B) - continuous animation state.
/// Maps to render crate's AnimationState enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EntityAnimationState {
    Idle = 0,
    Walk = 1,
    Sprint = 2,
    Attack = 3,
    Hurt = 4,
    Death = 5,
    Swim = 6,
    Fly = 7,
    Sleep = 8,
    Sit = 9,
    Eat = 10,
    BowPull = 11,
    ShieldBlock = 12,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntityAnimationStatePacket {
    pub entity_id: i32,
    pub state: EntityAnimationState,
}

impl crate::Encode for EntityAnimationStatePacket {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.entity_id);
        buf.put_u8(self.state as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityAnimationStatePacket {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 5 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i32();
        let state = match buf.get_u8() {
            0 => EntityAnimationState::Idle,
            1 => EntityAnimationState::Walk,
            2 => EntityAnimationState::Sprint,
            3 => EntityAnimationState::Attack,
            4 => EntityAnimationState::Hurt,
            5 => EntityAnimationState::Death,
            6 => EntityAnimationState::Swim,
            7 => EntityAnimationState::Fly,
            8 => EntityAnimationState::Sleep,
            9 => EntityAnimationState::Sit,
            10 => EntityAnimationState::Eat,
            11 => EntityAnimationState::BowPull,
            12 => EntityAnimationState::ShieldBlock,
            _ => {
                return Err(crate::ProtocolError::DecodeFailed(
                    "invalid entity animation state".into(),
                ));
            }
        };
        Ok(Self { entity_id, state })
    }
}

/// Entity Status packet (0x06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i8)]
pub enum EntityStatus {
    Hurt = 2,
    Death = 3,
    WolfTaming = 6,
    WolfTamed = 7,
    WolfShake = 8,
    Eat = 9,
    CriticalEffect = 10,
    MagicCriticalEffect = 11,
    Crouch = 12,
    Uncrouch = 13,
    HeartParticles = 14,
    VillagerHappy = 15,
    VillagerAngry = 16,
    ZombieVillagerConverting = 17,
    FireworkExplode = 18,
    AnimalInLove = 19,
    VillagerTrade = 20,
    SheepEatGrass = 21,
    IronGolemOfferFlower = 22,
    Respawn = 23,
    EnderDragonDeath = 24,
    TotemUse = 25,
    BeeSting = 26,
    BeePollen = 27,
    BeeDeath = 28,
    CamelDash = 29,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntityStatusPacket {
    pub entity_id: i32,
    pub status: EntityStatus,
}

impl crate::Encode for EntityStatusPacket {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.entity_id);
        buf.put_i8(self.status as i8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityStatusPacket {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 5 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i32();
        let status = match buf.get_i8() {
            2 => EntityStatus::Hurt,
            3 => EntityStatus::Death,
            6 => EntityStatus::WolfTaming,
            7 => EntityStatus::WolfTamed,
            8 => EntityStatus::WolfShake,
            9 => EntityStatus::Eat,
            10 => EntityStatus::CriticalEffect,
            11 => EntityStatus::MagicCriticalEffect,
            12 => EntityStatus::Crouch,
            13 => EntityStatus::Uncrouch,
            14 => EntityStatus::HeartParticles,
            15 => EntityStatus::VillagerHappy,
            16 => EntityStatus::VillagerAngry,
            17 => EntityStatus::ZombieVillagerConverting,
            18 => EntityStatus::FireworkExplode,
            19 => EntityStatus::AnimalInLove,
            20 => EntityStatus::VillagerTrade,
            21 => EntityStatus::SheepEatGrass,
            22 => EntityStatus::IronGolemOfferFlower,
            23 => EntityStatus::Respawn,
            24 => EntityStatus::EnderDragonDeath,
            25 => EntityStatus::TotemUse,
            26 => EntityStatus::BeeSting,
            27 => EntityStatus::BeePollen,
            28 => EntityStatus::BeeDeath,
            29 => EntityStatus::CamelDash,
            _ => {
                return Err(crate::ProtocolError::DecodeFailed(
                    "invalid entity status".into(),
                ));
            }
        };
        Ok(Self { entity_id, status })
    }
}

/// Entity Relative Move packet (0x07 / 0x31 in LCE).
/// LCE uses i16 entity ID and i8 deltas (position * 32, clamped to i8 range).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityRelativeMove {
    pub entity_id: i32,
    pub delta_x: i8,
    pub delta_y: i8,
    pub delta_z: i8,
    pub on_ground: bool,
}

impl crate::Encode for EntityRelativeMove {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        // LCE uses i16 for entity ID in movement packets
        buf.put_i16(self.entity_id as i16);
        buf.put_i8(self.delta_x);
        buf.put_i8(self.delta_y);
        buf.put_i8(self.delta_z);
        buf.put_u8(self.on_ground as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityRelativeMove {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        // i16 entity_id + 3*i8 deltas + u8 on_ground = 2 + 3 + 1 = 6 bytes minimum
        if buf.remaining() < 6 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i16() as i32;
        let delta_x = buf.get_i8();
        let delta_y = buf.get_i8();
        let delta_z = buf.get_i8();
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            delta_x,
            delta_y,
            delta_z,
            on_ground,
        })
    }
}

/// Entity Look packet (0x08 / 0x32 in LCE).
/// LCE uses i16 entity ID and u8 rotation angles (0-255 = 0-360°).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityLook {
    pub entity_id: i32,
    pub yaw: u8,
    pub pitch: u8,
    pub on_ground: bool,
}

impl crate::Encode for EntityLook {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i16(self.entity_id as i16);
        buf.put_u8(self.yaw);
        buf.put_u8(self.pitch);
        buf.put_u8(self.on_ground as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityLook {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        // i16 entity_id + u8 yaw + u8 pitch + u8 on_ground = 2 + 1 + 1 + 1 = 5 bytes minimum
        if buf.remaining() < 5 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i16() as i32;
        let yaw = buf.get_u8();
        let pitch = buf.get_u8();
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            yaw,
            pitch,
            on_ground,
        })
    }
}

/// Entity Look and Relative Move packet (0x09 / 0x33 in LCE).
/// LCE uses i16 entity ID, i8 deltas, and u8 rotation angles.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityLookAndRelativeMove {
    pub entity_id: i32,
    pub delta_x: i8,
    pub delta_y: i8,
    pub delta_z: i8,
    pub yaw: u8,
    pub pitch: u8,
    pub on_ground: bool,
}

impl crate::Encode for EntityLookAndRelativeMove {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i16(self.entity_id as i16);
        buf.put_i8(self.delta_x);
        buf.put_i8(self.delta_y);
        buf.put_i8(self.delta_z);
        buf.put_u8(self.yaw);
        buf.put_u8(self.pitch);
        buf.put_u8(self.on_ground as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityLookAndRelativeMove {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        // i16 entity_id + 3*i8 deltas + 2*u8 rotation + u8 on_ground = 2 + 3 + 2 + 1 = 8 bytes minimum
        if buf.remaining() < 8 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i16() as i32;
        let delta_x = buf.get_i8();
        let delta_y = buf.get_i8();
        let delta_z = buf.get_i8();
        let yaw = buf.get_u8();
        let pitch = buf.get_u8();
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            delta_x,
            delta_y,
            delta_z,
            yaw,
            pitch,
            on_ground,
        })
    }
}

/// Entity Teleport packet (0x0A / 0x34 in LCE).
/// LCE uses i16 entity ID, i32 fixed-point coordinates (position * 32), and u8 rotation angles.
/// For standard worlds (non-LARGE_WORLDS), coordinates are i16.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityTeleport {
    pub entity_id: i32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub yaw: u8,
    pub pitch: u8,
    pub on_ground: bool,
}

impl crate::Encode for EntityTeleport {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i16(self.entity_id as i16);
        // Use i32 for coordinates (LARGE_WORLDS format)
        buf.put_i32(self.x);
        buf.put_i32(self.y);
        buf.put_i32(self.z);
        buf.put_u8(self.yaw);
        buf.put_u8(self.pitch);
        buf.put_u8(self.on_ground as u8);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityTeleport {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        // i16 entity_id + 3*i32 coords + 2*u8 rotation + u8 on_ground = 2 + 12 + 2 + 1 = 17 bytes minimum
        if buf.remaining() < 17 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i16() as i32;
        let x = buf.get_i32();
        let y = buf.get_i32();
        let z = buf.get_i32();
        let yaw = buf.get_u8();
        let pitch = buf.get_u8();
        let on_ground = buf.get_u8() != 0;
        Ok(Self {
            entity_id,
            x,
            y,
            z,
            yaw,
            pitch,
            on_ground,
        })
    }
}

/// Entity Velocity packet (0x1E / 0x28 in LCE - SetEntityMotionPacket).
/// LCE encoding: entity ID (i16 with flag bit 0x0800 for byte encoding), velocity components.
/// Velocity = value / 8000.0, clamped to ±3.9.
/// If all components fit in i8 * 16, uses byte encoding (entity_id | 0x0800, then 3 bytes).
/// Otherwise uses short encoding (entity_id, then 3 i16).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityVelocity {
    pub entity_id: i32,
    pub velocity_x: i32,
    pub velocity_y: i32,
    pub velocity_z: i32,
}

impl crate::Encode for EntityVelocity {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        // Clamp velocity to ±3.9 and convert to i16 (value * 8000)
        const MAX_VEL: f64 = 3.9;
        let vx = (self.velocity_x as f64 / 8000.0).clamp(-MAX_VEL, MAX_VEL) * 8000.0;
        let vy = (self.velocity_y as f64 / 8000.0).clamp(-MAX_VEL, MAX_VEL) * 8000.0;
        let vz = (self.velocity_z as f64 / 8000.0).clamp(-MAX_VEL, MAX_VEL) * 8000.0;

        let vx_i16 = vx.round() as i16;
        let vy_i16 = vy.round() as i16;
        let vz_i16 = vz.round() as i16;

        // Check if we can use byte encoding (value * 16 fits in i8)
        let use_bytes = vx_i16 >= -128 * 16
            && vx_i16 < 128 * 16
            && vy_i16 >= -128 * 16
            && vy_i16 < 128 * 16
            && vz_i16 >= -128 * 16
            && vz_i16 < 128 * 16;

        let entity_id = self.entity_id as i16;
        if use_bytes {
            buf.put_i16(entity_id | 0x0800);
            buf.put_i8((vx_i16 / 16) as i8);
            buf.put_i8((vy_i16 / 16) as i8);
            buf.put_i8((vz_i16 / 16) as i8);
        } else {
            buf.put_i16(entity_id);
            buf.put_i16(vx_i16);
            buf.put_i16(vy_i16);
            buf.put_i16(vz_i16);
        }
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityVelocity {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 2 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let id_and_flag = buf.get_i16();
        let entity_id = (id_and_flag & 0x07FF) as i32;
        let use_bytes = (id_and_flag & 0x0800) != 0;

        let (velocity_x, velocity_y, velocity_z) = if use_bytes {
            if buf.remaining() < 3 {
                return Err(crate::ProtocolError::UnexpectedEof);
            }
            let vx = buf.get_i8() as i32 * 16;
            let vy = buf.get_i8() as i32 * 16;
            let vz = buf.get_i8() as i32 * 16;
            (vx, vy, vz)
        } else {
            if buf.remaining() < 6 {
                return Err(crate::ProtocolError::UnexpectedEof);
            }
            let vx = buf.get_i16() as i32;
            let vy = buf.get_i16() as i32;
            let vz = buf.get_i16() as i32;
            (vx, vy, vz)
        };

        Ok(Self {
            entity_id,
            velocity_x,
            velocity_y,
            velocity_z,
        })
    }
}

/// Entity Head Rotation packet (0x0B / 0x2F in LCE - RotateHeadPacket).
/// LCE uses i32 entity ID and u8 head yaw (0-255 = 0-360°).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityHeadRotation {
    pub entity_id: i32,
    pub head_yaw: u8,
}

impl crate::Encode for EntityHeadRotation {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.entity_id);
        buf.put_u8(self.head_yaw);
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityHeadRotation {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 5 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i32();
        let head_yaw = buf.get_u8();
        Ok(Self {
            entity_id,
            head_yaw,
        })
    }
}

/// Entity Metadata packet (0x0C).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityMetadata {
    pub entity_id: i32,
    pub metadata: Vec<EntityMetadataEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntityMetadataEntry {
    pub index: u8,
    pub data_type: EntityMetadataType,
    pub data: EntityMetadataValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EntityMetadataType {
    Byte = 0,
    Short = 1,
    Int = 2,
    Float = 3,
    String = 4,
    Slot = 5,
    Position = 6,
    // Add more as needed
}

impl EntityMetadataType {
    fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Byte),
            1 => Some(Self::Short),
            2 => Some(Self::Int),
            3 => Some(Self::Float),
            4 => Some(Self::String),
            5 => Some(Self::Slot),
            6 => Some(Self::Position),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EntityMetadataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    String(String),
    Slot(crate::play::ItemStack),
    Position { x: i32, y: i32, z: i32 },
    // Add more as needed
}

impl crate::Encode for EntityMetadata {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.entity_id);
        for entry in &self.metadata {
            buf.put_u8(entry.index);
            buf.put_u8(entry.data_type as u8);
            match &entry.data {
                EntityMetadataValue::Byte(v) => buf.put_i8(*v),
                EntityMetadataValue::Short(v) => buf.put_i16(*v),
                EntityMetadataValue::Int(v) => buf.put_i32(*v),
                EntityMetadataValue::Float(v) => buf.put_f32(*v),
                EntityMetadataValue::String(v) => crate::write_string(buf, v),
                EntityMetadataValue::Slot(v) => v.encode(buf)?,
                EntityMetadataValue::Position { x, y, z } => {
                    buf.put_i32(*x);
                    buf.put_i32(*y);
                    buf.put_i32(*z);
                }
            }
        }
        buf.put_u8(0xFF); // Terminator
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityMetadata {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 4 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i32();
        let mut metadata = Vec::new();
        loop {
            if buf.remaining() < 1 {
                return Err(crate::ProtocolError::UnexpectedEof);
            }
            let index = buf.get_u8();
            if index == 0xFF {
                break;
            }
            if buf.remaining() < 1 {
                return Err(crate::ProtocolError::UnexpectedEof);
            }
            let data_type = match EntityMetadataType::from_u8(buf.get_u8()) {
                Some(t) => t,
                None => {
                    return Err(crate::ProtocolError::DecodeFailed(
                        "invalid metadata type".into(),
                    ));
                }
            };
            let data = match data_type {
                EntityMetadataType::Byte => {
                    if buf.remaining() < 1 {
                        return Err(crate::ProtocolError::UnexpectedEof);
                    }
                    EntityMetadataValue::Byte(buf.get_i8())
                }
                EntityMetadataType::Short => {
                    if buf.remaining() < 2 {
                        return Err(crate::ProtocolError::UnexpectedEof);
                    }
                    EntityMetadataValue::Short(buf.get_i16())
                }
                EntityMetadataType::Int => {
                    if buf.remaining() < 4 {
                        return Err(crate::ProtocolError::UnexpectedEof);
                    }
                    EntityMetadataValue::Int(buf.get_i32())
                }
                EntityMetadataType::Float => {
                    if buf.remaining() < 4 {
                        return Err(crate::ProtocolError::UnexpectedEof);
                    }
                    EntityMetadataValue::Float(buf.get_f32())
                }
                EntityMetadataType::String => EntityMetadataValue::String(crate::read_string(buf)?),
                EntityMetadataType::Slot => {
                    EntityMetadataValue::Slot(crate::play::ItemStack::decode(buf)?)
                }
                EntityMetadataType::Position => {
                    if buf.remaining() < 12 {
                        return Err(crate::ProtocolError::UnexpectedEof);
                    }
                    EntityMetadataValue::Position {
                        x: buf.get_i32(),
                        y: buf.get_i32(),
                        z: buf.get_i32(),
                    }
                }
            };
            metadata.push(EntityMetadataEntry {
                index,
                data_type,
                data,
            });
        }
        Ok(Self {
            entity_id,
            metadata,
        })
    }
}

/// Entity Equipment packet (0x0F).
#[derive(Debug, Clone, PartialEq)]
pub struct EntityEquipment {
    pub entity_id: i32,
    pub slot: EquipmentSlot,
    pub item: crate::play::ItemStack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EquipmentSlot {
    MainHand = 0,
    OffHand = 1,
    Feet = 2,
    Legs = 3,
    Chest = 4,
    Head = 5,
}

impl crate::Encode for EntityEquipment {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        buf.put_i32(self.entity_id);
        buf.put_u8(self.slot as u8);
        self.item.encode(buf)?;
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for EntityEquipment {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        if buf.remaining() < 6 {
            return Err(crate::ProtocolError::UnexpectedEof);
        }
        let entity_id = buf.get_i32();
        let slot = match buf.get_u8() {
            0 => EquipmentSlot::MainHand,
            1 => EquipmentSlot::OffHand,
            2 => EquipmentSlot::Feet,
            3 => EquipmentSlot::Legs,
            4 => EquipmentSlot::Chest,
            5 => EquipmentSlot::Head,
            _ => {
                return Err(crate::ProtocolError::DecodeFailed(
                    "invalid equipment slot".into(),
                ));
            }
        };
        let item = crate::play::ItemStack::decode(buf)?;
        Ok(Self {
            entity_id,
            slot,
            item,
        })
    }
}

/// Remove Entity packet (0x1D in older versions, but we need despawn).
#[derive(Debug, Clone, PartialEq)]
pub struct RemoveEntity {
    pub entity_ids: Vec<i32>,
}

impl crate::Encode for RemoveEntity {
    fn encode(&self, buf: &mut bytes::BytesMut) -> Result<(), crate::ProtocolError> {
        crate::write_varint(buf, self.entity_ids.len() as i32)?;
        for &id in &self.entity_ids {
            buf.put_i32(id);
        }
        Ok(())
    }
}

impl<'a> crate::Decode<'a> for RemoveEntity {
    fn decode(buf: &mut bytes::BytesMut) -> Result<Self, crate::ProtocolError> {
        let count = crate::read_varint(buf)? as usize;
        let mut entity_ids = Vec::with_capacity(count);
        for _ in 0..count {
            entity_ids.push(buf.get_i32());
        }
        Ok(Self { entity_ids })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Decode, Encode};
    use bytes::BytesMut;
    use uuid::Uuid;

    #[test]
    fn test_keep_alive_roundtrip() {
        let packet = KeepAlive { id: 12345 };
        let mut buf = BytesMut::new();
        packet.encode(&mut buf).unwrap();
        let mut decode_buf = buf.clone();
        let decoded = KeepAlive::decode(&mut decode_buf).unwrap();
        assert_eq!(decoded, packet);
    }

    #[test]
    fn test_player_position_roundtrip() {
        let packet = PlayerPosition {
            x: 100.5,
            y: 64.0,
            z: -50.2,
            on_ground: true,
        };
        let mut buf = BytesMut::new();
        packet.encode(&mut buf).unwrap();
        let mut decode_buf = buf.clone();
        let decoded = PlayerPosition::decode(&mut decode_buf).unwrap();
        assert_eq!(decoded, packet);
    }

    #[test]
    fn test_chat_message_roundtrip() {
        let packet = ChatMessage {
            message: "Hello, world!".to_string(),
        };
        let mut buf = BytesMut::new();
        packet.encode(&mut buf).unwrap();
        let mut decode_buf = buf.clone();
        let decoded = ChatMessage::decode(&mut decode_buf).unwrap();
        assert_eq!(decoded, packet);
    }

    #[test]
    fn test_held_item_change_roundtrip() {
        let packet = HeldItemChange { slot: 3 };
        let mut buf = BytesMut::new();
        packet.encode(&mut buf).unwrap();
        let mut decode_buf = buf.clone();
        let decoded = HeldItemChange::decode(&mut decode_buf).unwrap();
        assert_eq!(decoded, packet);
    }

    #[test]
    fn test_player_digging_roundtrip() {
        let packet = PlayerDigging {
            status: DigStatus::StartedDigging,
            x: 10,
            y: 64,
            z: 20,
            face: 1,
        };
        let mut buf = BytesMut::new();
        packet.encode(&mut buf).unwrap();
        let mut decode_buf = buf.clone();
        let decoded = PlayerDigging::decode(&mut decode_buf).unwrap();
        assert_eq!(decoded, packet);
    }

    #[test]
    fn test_join_game_roundtrip() {
        let packet = JoinGame {
            entity_id: 1,
            is_hardcore: false,
            dimension: Dimension::Overworld,
            difficulty: Difficulty::Normal,
            max_players: 20,
            level_type: "default".to_string(),
            reduced_debug_info: false,
            enable_respawn_screen: true,
            is_debug: false,
            is_flat: false,
        };
        let mut buf = BytesMut::new();
        packet.encode(&mut buf).unwrap();
        let mut decode_buf = buf.clone();
        let decoded = JoinGame::decode(&mut decode_buf).unwrap();
        assert_eq!(decoded, packet);
    }
}
