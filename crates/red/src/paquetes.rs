//! Mensajes de red, generados por `migracion/paquetes.py` desde los XML del servidor. No editar.
#![allow(dead_code, clippy::too_many_arguments, clippy::wrong_self_convention)]
#![cfg_attr(rustfmt, rustfmt_skip)]

pub mod conexion {
use super::super::campos::*;

/// This packet is sent by the client after the user clicked on an entry of the server list.
pub fn connection_info_request(server_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF4, Some(0x03), 6);
    poner(&mut p, 4, &server_id.to_le_bytes());
    cerrar(p)
}

/// This packet is sent by the server after the client requested the connection information of a server. This happens after the user clicked on a server.
#[derive(Clone, Copy)]
pub struct ConnectionInfo<'a>(&'a [u8]);

impl<'a> ConnectionInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF4, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 22 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn ip_address(&self) -> String { texto(self.0, 4, 16) }
    pub fn port(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 20)) }
}


/// This packet is sent by the client after it connected and received the 'Hello' message.
pub fn server_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF4, Some(0x06), 4);
    cerrar(p)
}

/// This packet is sent by the server after the client requested the current server list.
#[derive(Clone, Copy)]
pub struct ServerListResponse<'a>(&'a [u8]);

impl<'a> ServerListResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF4, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn server_count(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn servers(&self) -> impl Iterator<Item = ServerListResponseServerLoadInfo<'a>> + use<'a> { parte(self.0, 7, usize::MAX).as_chunks::<4>().0.iter().take(usize::MAX).map(|e| ServerListResponseServerLoadInfo(e)) }
}

/// Un elemento de [`ServerListResponse`].
#[derive(Clone, Copy)]
pub struct ServerListResponseServerLoadInfo<'a>(&'a [u8]);

impl<'a> ServerListResponseServerLoadInfo<'a> {
    pub fn server_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
    pub fn load_percentage(&self) -> u8 { byte(self.0, 2) }
}


/// This packet is sent by the client (below season 1) after it connected and received the 'Hello' message.
pub fn server_list_request_old() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF4, Some(0x02), 4);
    cerrar(p)
}

/// This packet is sent by the server (below season 1) after the client requested the current server list.
#[derive(Clone, Copy)]
pub struct ServerListResponseOld<'a>(&'a [u8]);

impl<'a> ServerListResponseOld<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF4, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn server_count(&self) -> u8 { byte(self.0, 5) }
    pub fn servers(&self) -> impl Iterator<Item = ServerListResponseOldServerLoadInfo<'a>> + use<'a> { parte(self.0, 6, usize::MAX).as_chunks::<2>().0.iter().take(usize::MAX).map(|e| ServerListResponseOldServerLoadInfo(e)) }
}

/// Un elemento de [`ServerListResponseOld`].
#[derive(Clone, Copy)]
pub struct ServerListResponseOldServerLoadInfo<'a>(&'a [u8]);

impl<'a> ServerListResponseOldServerLoadInfo<'a> {
    pub fn server_id(&self) -> u8 { byte(self.0, 0) }
    pub fn load_percentage(&self) -> u8 { byte(self.0, 1) }
}


/// This packet is sent by the server after the client connected to the server.
#[derive(Clone, Copy)]
pub struct Hello<'a>(&'a [u8]);

impl<'a> Hello<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x00, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// This packet is sent by the client (launcher) to check if the patch version is high enough to be able to connect to the server.
pub fn patch_check_request(major_version: u8, minor_version: u8, patch_version: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x02, None, 6);
    poner(&mut p, 3, &[major_version]);
    poner(&mut p, 4, &[minor_version]);
    poner(&mut p, 5, &[patch_version]);
    cerrar(p)
}

/// This packet is sent by the server after the client (launcher) requested the to check the patch version and it was high enough.
#[derive(Clone, Copy)]
pub struct PatchVersionOkay<'a>(&'a [u8]);

impl<'a> PatchVersionOkay<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x02, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 3 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// This packet is sent by the server after the client (launcher) requested to check the patch version and it requires an update.
#[derive(Clone, Copy)]
pub struct ClientNeedsPatch<'a>(&'a [u8]);

impl<'a> ClientNeedsPatch<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x05, Some(0x1));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn patch_version(&self) -> u8 { byte(self.0, 4) }
    pub fn patch_address(&self) -> String { texto(self.0, 6, usize::MAX) }
}


}

pub mod envio {
use super::super::campos::*;

pub mod trade_button_state {
    pub const UNCHECKED: u8 = 0;
    pub const CHECKED: u8 = 1;
    pub const RED: u8 = 2;
}

pub mod storage_type {
    pub const INVENTORY: u8 = 0;
    pub const VAULT: u8 = 1;
    pub const TRADE_OWN: u8 = 2;
    pub const TRADE_OTHER: u8 = 3;
    pub const CRAFTING: u8 = 4;
    pub const PERSONAL_SHOP: u8 = 5;
    pub const NPC_SHOP: u8 = 6;
    pub const INVENTORY_PET_SLOT: u8 = 254;
}

pub mod pet_type {
    pub const DARK_RAVEN: u8 = 0;
    pub const DARK_HORSE: u8 = 1;
}

pub mod pet_command_mode {
    pub const NORMAL: u8 = 0;
    pub const ATTACK_RANDOM: u8 = 1;
    pub const ATTACK_WITH_OWNER: u8 = 2;
    pub const ATTACK_TARGET: u8 = 3;
}

pub mod gens_type {
    pub const UNDEFINED: u8 = 0;
    pub const DUPRIAN: u8 = 1;
    pub const VANERT: u8 = 2;
}

pub mod guild_relationship_type {
    pub const UNDEFINED: u8 = 0;
    pub const ALLIANCE: u8 = 1;
    pub const HOSTILITY: u8 = 2;
}

pub mod guild_request_type {
    pub const UNDEFINED: u8 = 0;
    pub const JOIN: u8 = 1;
    pub const LEAVE: u8 = 2;
}

pub mod castle_siege_tax_type {
    pub const UNDEFINED: u8 = 0;
    pub const CHAOS_MACHINE: u8 = 1;
    pub const STORE: u8 = 2;
    pub const HUNTING_ZONE_ENTRANCE_FEE: u8 = 3;
}

pub mod castle_siege_guild_command_type {
    pub const ATTACK: u8 = 0;
    pub const DEFEND: u8 = 1;
    pub const WAIT: u8 = 2;
}

/// This packet is sent by the client every few seconds. It contains the current "TickCount" of the client operating system and the attack speed of the selected character.
pub fn ping(tick_count: u32, attack_speed: u16, magic_speed: u16) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x0E, Some(0x00), 12);
    poner(&mut p, 4, &tick_count.to_le_bytes());
    poner(&mut p, 8, &attack_speed.to_le_bytes());
    poner(&mut p, 10, &magic_speed.to_le_bytes());
    cerrar(p)
}

/// This packet is sent by the client as a response to a request with a challenge value.
pub fn checksum_response(checksum: u32) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x03, None, 8);
    poner(&mut p, 4, &checksum.to_le_bytes());
    cerrar(p)
}

/// A player sends a public chat message.
pub fn public_chat_message(character: &str, message: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x00, None, 13);
    poner(&mut p, 3, hasta(character, 10));
    p.extend_from_slice(message.as_bytes());
    p.push(0);
    cerrar(p)
}

/// A player sends a private chat message to a specific target player.
pub fn whisper_message(receiver_name: &str, message: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x02, None, 13);
    poner(&mut p, 3, hasta(receiver_name, 10));
    p.extend_from_slice(message.as_bytes());
    p.push(0);
    cerrar(p)
}

/// The player tries to log into the game.
pub fn login_long_password(username: &[u8; 10], password: &[u8; 20], tick_count: u32, client_version: &[u8; 5], client_serial: &[u8; 16]) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xF1, Some(0x01), 60);
    poner(&mut p, 4, username);
    poner(&mut p, 14, password);
    poner(&mut p, 34, &tick_count.to_be_bytes());
    poner(&mut p, 38, client_version);
    poner(&mut p, 43, client_serial);
    cerrar(p)
}

/// The player tries to log into the game.
pub fn login_short_password(username: &[u8; 10], password: &[u8; 10], tick_count: u32, client_version: &[u8; 5], client_serial: &[u8; 16]) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xF1, Some(0x01), 50);
    poner(&mut p, 4, username);
    poner(&mut p, 14, password);
    poner(&mut p, 24, &tick_count.to_be_bytes());
    poner(&mut p, 28, client_version);
    poner(&mut p, 33, client_serial);
    cerrar(p)
}

/// The player tries to log into the game with a login ticket instead of a password, e.g. after signing in on a website.
pub fn login_with_ticket(token: &str, tick_count: u32, client_version: &[u8; 5], client_serial: &[u8; 16]) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xF1, Some(0x10), 72);
    poner(&mut p, 4, hasta(token, 43));
    poner(&mut p, 47, &tick_count.to_be_bytes());
    poner(&mut p, 51, client_version);
    poner(&mut p, 56, client_serial);
    cerrar(p)
}

/// When the client wants to leave the game in various ways.
pub fn log_out(type_: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xF1, Some(0x02), 5);
    poner(&mut p, 4, &[type_]);
    cerrar(p)
}

/// When the client wants to leave the game in various ways.
pub fn log_out_by_cheat_detection(type_: u8, param: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xF1, Some(0x03), 6);
    poner(&mut p, 4, &[type_]);
    poner(&mut p, 5, &[param]);
    cerrar(p)
}

/// Unknown?
pub fn reset_character_point_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF2, Some(0x00), 4);
    cerrar(p)
}

/// The player wants to set a price of an item which is inside his personal item shop.
pub fn player_shop_set_item_price(item_slot: u8, price: u32) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x3F, Some(0x01), 9);
    poner(&mut p, 4, &[item_slot]);
    poner(&mut p, 5, &price.to_le_bytes());
    cerrar(p)
}

/// The player wants to open his personal item shop.
pub fn player_shop_open(store_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x3F, Some(0x02), 40);
    poner(&mut p, 4, hasta(store_name, 36));
    cerrar(p)
}

/// The player wants to close his personal item shop.
pub fn player_shop_close() -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x3F, Some(0x03), 4);
    cerrar(p)
}

/// A player opens a shop of another player.
pub fn player_shop_item_list_request(player_id: u16, player_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x3F, Some(0x05), 16);
    poner(&mut p, 4, &player_id.to_be_bytes());
    poner(&mut p, 6, hasta(player_name, 10));
    cerrar(p)
}

/// A player wants to buy the item of another players shop.
pub fn player_shop_item_buy_request(player_id: u16, player_name: &str, item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x3F, Some(0x06), 17);
    poner(&mut p, 4, &player_id.to_be_bytes());
    poner(&mut p, 6, hasta(player_name, 10));
    poner(&mut p, 16, &[item_slot]);
    cerrar(p)
}

/// A player closes the dialog of another players shop.
pub fn player_shop_close_other(player_id: u16, player_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x3F, Some(0x07), 16);
    poner(&mut p, 4, &player_id.to_be_bytes());
    poner(&mut p, 6, hasta(player_name, 10));
    cerrar(p)
}

/// The player wants to set a price of an item which is inside his personal item shop, in zen or in one of the price types which are allowed by the server (see PlayerShopPriceTypesExtended).
pub fn player_shop_set_item_price_extended(money_price: u32, price_item_type: u16, required_item_amount: u16, item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x3F, Some(0x09), 13);
    poner(&mut p, 4, &money_price.to_le_bytes());
    poner(&mut p, 8, &price_item_type.to_le_bytes());
    poner(&mut p, 10, &required_item_amount.to_le_bytes());
    poner(&mut p, 12, &[item_slot]);
    cerrar(p)
}

/// A player requests to pick up an item which is laying on the ground in the near of the players character.
pub fn pickup_item_request(item_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x22, None, 5);
    poner(&mut p, 3, &item_id.to_be_bytes());
    cerrar(p)
}

/// A player requests to drop on item of his inventory on the ground.
pub fn drop_item_request(target_x: u8, target_y: u8, item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x23, None, 6);
    poner(&mut p, 3, &[target_x]);
    poner(&mut p, 4, &[target_y]);
    poner(&mut p, 5, &[item_slot]);
    cerrar(p)
}

/// A player requests to move an item within or between his available item storage, such as inventory, vault, trade or chaos machine.
pub fn item_move_request(from_storage: u8, from_slot: u8, item_data: &[u8; 12], to_storage: u8, to_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x24, None, 19);
    poner(&mut p, 3, &[from_storage]);
    poner(&mut p, 4, &[from_slot]);
    poner(&mut p, 5, item_data);
    poner(&mut p, 17, &[to_storage]);
    poner(&mut p, 18, &[to_slot]);
    cerrar(p)
}

/// A player requests to move an item within or between his available item storage, such as inventory, vault, trade or chaos machine.
pub fn item_move_request_extended(from_storage: u8, from_slot: u8, to_storage: u8, to_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x24, None, 7);
    poner(&mut p, 3, &[from_storage]);
    poner(&mut p, 4, &[from_slot]);
    poner(&mut p, 5, &[to_storage]);
    poner(&mut p, 6, &[to_slot]);
    cerrar(p)
}

/// A player requests to 'consume' an item. This can be a potion which recovers some kind of attribute, or a jewel to upgrade a target item.
pub fn consume_item_request(item_slot: u8, target_slot: u8, fruit_consumption: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x26, None, 6);
    poner(&mut p, 3, &[item_slot]);
    poner(&mut p, 4, &[target_slot]);
    poner(&mut p, 5, &[fruit_consumption]);
    cerrar(p)
}

pub mod fruit_usage {
    pub const ADD_POINTS: u8 = 0;
    pub const REMOVE_POINTS: u8 = 1;
}

/// A player wants to talk to an NPC.
pub fn talk_to_npc_request(npc_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x30, None, 5);
    poner(&mut p, 3, &npc_id.to_be_bytes());
    cerrar(p)
}

/// A player closes the dialog which was opened by an interaction with a NPC.
pub fn close_npc_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x31, None, 3);
    cerrar(p)
}

/// A player wants to buy an item from an opened NPC merchant.
pub fn buy_item_from_npc_request(item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x32, None, 4);
    poner(&mut p, 3, &[item_slot]);
    cerrar(p)
}

/// A player wants to sell an item of his inventory to the opened NPC merchant.
pub fn sell_item_to_npc_request(item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x33, None, 4);
    poner(&mut p, 3, &[item_slot]);
    cerrar(p)
}

/// A player wants to repair an item of his inventory.
pub fn repair_item_request(item_slot: u8, is_self_repair: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x34, None, 5);
    poner(&mut p, 3, &[item_slot]);
    poner_bits(&mut p, 4, u8::from(is_self_repair), 1, 0);
    cerrar(p)
}

/// A player selected to warp by selecting an entry in the warp list (configured in game client files).
pub fn warp_command_request(command_key: u32, warp_info_index: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x8E, Some(0x02), 10);
    poner(&mut p, 4, &command_key.to_le_bytes());
    poner(&mut p, 8, &warp_info_index.to_le_bytes());
    cerrar(p)
}

/// Usually: When the player enters an area on the game map which is configured as gate at the client data files. In the special case of wizards, this packet is also used for the teleport skill. When this is the case, GateNumber is 0 and the target coordinates are specified.
pub fn enter_gate_request(gate_number: u16, teleport_target_x: u8, teleport_target_y: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x1C, None, 8);
    poner(&mut p, 4, &gate_number.to_le_bytes());
    poner(&mut p, 6, &[teleport_target_x]);
    poner(&mut p, 7, &[teleport_target_y]);
    cerrar(p)
}

/// A wizard uses the 'Teleport Ally' skill to teleport a party member of his view range to a nearby coordinate.
pub fn teleport_target(target_id: u16, teleport_target_x: u8, teleport_target_y: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xB0, None, 7);
    poner(&mut p, 3, &target_id.to_le_bytes());
    poner(&mut p, 5, &[teleport_target_x]);
    poner(&mut p, 6, &[teleport_target_y]);
    cerrar(p)
}

/// After the client connected to another server due map change.
pub fn server_change_authentication(account_xor3: &[u8; 12], character_name_xor3: &[u8; 12], auth_code1: u32, auth_code2: u32, auth_code3: u32, auth_code4: u32, tick_count: u32, client_version: &[u8; 5], client_serial: &[u8; 16]) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xB1, Some(0x01), 69);
    poner(&mut p, 4, account_xor3);
    poner(&mut p, 16, character_name_xor3);
    poner(&mut p, 28, &auth_code1.to_le_bytes());
    poner(&mut p, 32, &auth_code2.to_le_bytes());
    poner(&mut p, 36, &auth_code3.to_le_bytes());
    poner(&mut p, 40, &auth_code4.to_le_bytes());
    poner(&mut p, 44, &tick_count.to_le_bytes());
    poner(&mut p, 48, client_version);
    poner(&mut p, 53, client_serial);
    cerrar(p)
}

/// The player opened a castle siege npc and requests the current castle siege status information.
pub fn castle_siege_status_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x00), 4);
    cerrar(p)
}

/// The player opened a castle siege npc to register his guild alliance.
pub fn castle_siege_registration_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x01), 4);
    cerrar(p)
}

/// The player opened a castle siege npc to un-register his guild alliance.
pub fn castle_siege_unregister_request(is_giving_up: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x02), 5);
    poner_bits(&mut p, 4, u8::from(is_giving_up), 1, 0);
    cerrar(p)
}

/// The player opened a castle siege npc and requests the state about the own registration.
pub fn castle_siege_registration_state_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x03), 4);
    cerrar(p)
}

/// The player opened a castle siege npc and adds a guild mark to his guilds registration.
pub fn castle_siege_mark_registration(item_index: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x04), 5);
    poner(&mut p, 4, &[item_index]);
    cerrar(p)
}

/// The player opened a castle siege npc and requests to buy a gate or statue for a specific position (index)..
pub fn castle_siege_defense_buy_request(npc_number: u32, npc_index: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x05), 12);
    poner(&mut p, 4, &npc_number.to_le_bytes());
    poner(&mut p, 8, &npc_index.to_le_bytes());
    cerrar(p)
}

/// The player opened a castle siege npc and requests to repair a gate or statue at a specific position (index)..
pub fn castle_siege_defense_repair_request(npc_number: u32, npc_index: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x06), 12);
    poner(&mut p, 4, &npc_number.to_le_bytes());
    poner(&mut p, 8, &npc_index.to_le_bytes());
    cerrar(p)
}

/// The player opened a castle siege npc and requests to upgrade a gate or statue at a specific position (index)..
pub fn castle_siege_defense_upgrade_request(npc_number: u32, npc_index: u32, npc_upgrade_type: u32, npc_upgrade_value: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x07), 20);
    poner(&mut p, 4, &npc_number.to_le_bytes());
    poner(&mut p, 8, &npc_index.to_le_bytes());
    poner(&mut p, 12, &npc_upgrade_type.to_le_bytes());
    poner(&mut p, 16, &npc_upgrade_value.to_le_bytes());
    cerrar(p)
}

/// The guild master opened a castle siege npc to manage the castle.
pub fn castle_siege_tax_info_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x08), 4);
    cerrar(p)
}

/// The guild master wants to change the tax rate in the castle npc.
pub fn castle_siege_tax_change_request(tax_type: u8, tax_value: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x09), 9);
    poner(&mut p, 4, &[tax_type]);
    poner(&mut p, 5, &tax_value.to_be_bytes());
    cerrar(p)
}

/// The guild master wants to withdraw the tax money from the castle npc.
pub fn castle_siege_tax_money_withdraw(amount: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x10), 8);
    poner(&mut p, 4, &amount.to_be_bytes());
    cerrar(p)
}

/// The guild member of the castle owner wants to toggle the gate switch.
pub fn toggle_castle_gate_request(is_open: bool, gate_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x12), 7);
    poner_bits(&mut p, 4, u8::from(is_open), 1, 0);
    poner(&mut p, 5, &gate_id.to_be_bytes());
    cerrar(p)
}

/// The guild master sent a command to his guild during the castle siege event.
pub fn castle_guild_command(team: u8, position_x: u8, position_y: u8, command: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x1D), 8);
    poner(&mut p, 4, &[team]);
    poner(&mut p, 5, &[position_x]);
    poner(&mut p, 6, &[position_y]);
    poner(&mut p, 7, &[command]);
    cerrar(p)
}

/// A guild member of the castle owners wants to enter the hunting zone (e.g. Land of Trials).
pub fn castle_siege_hunting_zone_entrance_setting(is_public: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB2, Some(0x1F), 5);
    poner_bits(&mut p, 4, u8::from(is_public), 1, 0);
    cerrar(p)
}

/// The guild master opened the castle npc and the client needs a list of all gates.
pub fn castle_siege_gate_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB3, Some(0x01), 4);
    cerrar(p)
}

/// The guild master opened the castle npc and the client needs a list of all statues.
pub fn castle_siege_statue_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB3, Some(0x02), 4);
    cerrar(p)
}

/// The guild master opened an npc and needs the list of registered guilds for the next siege.
pub fn castle_siege_registered_guilds_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB4, None, 3);
    cerrar(p)
}

/// The guild master opened an npc and needs the list of current guilds which are the castle owners.
pub fn castle_owner_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB5, None, 3);
    cerrar(p)
}

/// A player wants to fire a catapult during the castle siege event.
pub fn fire_catapult_request(catapult_id: u16, target_area_index: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB7, Some(0x01), 7);
    poner(&mut p, 4, &catapult_id.to_be_bytes());
    poner(&mut p, 6, &[target_area_index]);
    cerrar(p)
}

/// After the player fired a catapult and hit another catapult.
pub fn weapon_explosion_request(catapult_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB7, Some(0x04), 6);
    poner(&mut p, 4, &catapult_id.to_be_bytes());
    cerrar(p)
}

/// The client requests the guild logo of the current castle owner guild.
pub fn guild_logo_of_castle_owner_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB9, Some(0x02), 4);
    cerrar(p)
}

/// A guild member of the castle owners wants to enter the hunting zone (e.g. Land of Trials).
pub fn castle_siege_hunting_zone_enter_request(money: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xB9, Some(0x05), 8);
    poner(&mut p, 4, &money.to_le_bytes());
    cerrar(p)
}

/// A player enters the crywolf map.
pub fn crywolf_info_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBD, Some(0x00), 4);
    cerrar(p)
}

/// A player wants to make a contract at the crywolf statue for the crywolf event.
pub fn crywolf_contract_request(statue_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBD, Some(0x03), 6);
    poner(&mut p, 4, &statue_id.to_be_bytes());
    cerrar(p)
}

/// A player opens an item crafting dialog, e.g. the chaos machine.
pub fn crywolf_chaos_rate_benefit_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBD, Some(0x09), 4);
    cerrar(p)
}

/// ?.
pub fn white_angel_item_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD0, Some(0x03), 4);
    cerrar(p)
}

/// A player is running the quest "Infiltrate The Barracks of Balgass" (nr. 5), talking to the Werewolf npc in Crywolf.
pub fn enter_on_werewolf_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD0, Some(0x07), 4);
    cerrar(p)
}

/// A player is running the quest "Into the 'Darkness' Zone" (nr. 6), talking to the gatekeeper npc in 'Barracks of Balgass'.
pub fn enter_on_gatekeeper_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD0, Some(0x08), 4);
    cerrar(p)
}

/// The player talks to the npc "Leo the Helper" and requests an item.
pub fn leo_helper_item_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD0, Some(0x09), 4);
    cerrar(p)
}

/// The player talks to the npc "Snowman" in Santa Village and requests to warp back to devias.
pub fn move_to_devias_by_snowman_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD0, Some(0x0A), 4);
    cerrar(p)
}

/// The player talks to the npc "Santa Claus" and requests an item.
pub fn santa_claus_item_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD0, Some(0x10), 4);
    cerrar(p)
}

/// A player talks with the kanturu entrance npc, and shows the enter dialog.
pub fn kanturu_info_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD1, Some(0x00), 4);
    cerrar(p)
}

/// A player requests to enter the kanturu event map.
pub fn kanturu_enter_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD1, Some(0x01), 4);
    cerrar(p)
}

/// ?
pub fn raklion_state_info_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD1, Some(0x10), 4);
    cerrar(p)
}

/// The client needs information about how many cash shop points (WCoinC, WCoinP, GoblinPoints) are available to the player.
pub fn cash_shop_point_info_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD2, Some(0x01), 4);
    cerrar(p)
}

/// The player opens or closes the cash shop dialog.
pub fn cash_shop_open_state(is_closed: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD2, Some(0x02), 5);
    poner_bits(&mut p, 4, u8::from(is_closed), 1, 0);
    cerrar(p)
}

/// The player wants to buy an item in the cash shop.
pub fn cash_shop_item_buy_request(package_main_index: u32, category: u32, product_main_index: u32, item_index: u16, coin_index: u32, mileage_flag: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD2, Some(0x03), 23);
    poner(&mut p, 4, &package_main_index.to_le_bytes());
    poner(&mut p, 8, &category.to_le_bytes());
    poner(&mut p, 12, &product_main_index.to_le_bytes());
    poner(&mut p, 16, &item_index.to_le_bytes());
    poner(&mut p, 18, &coin_index.to_le_bytes());
    poner(&mut p, 22, &[mileage_flag]);
    cerrar(p)
}

/// The player wants to send a gift to another player.
pub fn cash_shop_item_gift_request(package_main_index: u32, category: u32, product_main_index: u32, item_index: u16, coin_index: u32, mileage_flag: u8, gift_receiver_name: &str, gift_text: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD2, Some(0x04), 238);
    poner(&mut p, 4, &package_main_index.to_le_bytes());
    poner(&mut p, 8, &category.to_le_bytes());
    poner(&mut p, 12, &product_main_index.to_le_bytes());
    poner(&mut p, 20, &item_index.to_le_bytes());
    poner(&mut p, 22, &coin_index.to_le_bytes());
    poner(&mut p, 26, &[mileage_flag]);
    poner(&mut p, 27, hasta(gift_receiver_name, 11));
    poner(&mut p, 38, hasta(gift_text, 200));
    cerrar(p)
}

/// The player opened the cash shop dialog or used paging of the storage.
pub fn cash_shop_storage_list_request(page_index: u32, inventory_type: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD2, Some(0x05), 10);
    poner(&mut p, 4, &page_index.to_le_bytes());
    poner(&mut p, 8, &[inventory_type]);
    cerrar(p)
}

/// The player wants to delete an item of the cash shop storage.
pub fn cash_shop_delete_storage_item_request(base_item_code: u32, main_item_code: u32, product_type: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD2, Some(0x0A), 13);
    poner(&mut p, 4, &base_item_code.to_le_bytes());
    poner(&mut p, 8, &main_item_code.to_le_bytes());
    poner(&mut p, 12, &[product_type]);
    cerrar(p)
}

/// The player wants to get or consume an item which is in the cash shop storage.
pub fn cash_shop_storage_item_consume_request(base_item_code: u32, main_item_code: u32, item_index: u16, product_type: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD2, Some(0x0B), 15);
    poner(&mut p, 4, &base_item_code.to_le_bytes());
    poner(&mut p, 8, &main_item_code.to_le_bytes());
    poner(&mut p, 12, &item_index.to_le_bytes());
    poner(&mut p, 14, &[product_type]);
    cerrar(p)
}

/// When the player wants to see through the event item list.
pub fn cash_shop_event_item_list_request(category_index: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD2, Some(0x13), 8);
    poner(&mut p, 4, &category_index.to_le_bytes());
    cerrar(p)
}

/// The player wants to unlock the protected vault with a pin.
pub fn unlock_vault(pin: u16, password: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x83, Some(0x00), 26);
    poner(&mut p, 4, &pin.to_le_bytes());
    poner(&mut p, 6, hasta(password, 20));
    cerrar(p)
}

/// The player wants to set a new pin for the vault when it's in unlocked state.
pub fn set_vault_pin(pin: u16, password: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x83, Some(0x01), 26);
    poner(&mut p, 4, &pin.to_le_bytes());
    poner(&mut p, 6, hasta(password, 20));
    cerrar(p)
}

/// The player wants to remove the pin for the vault when it's in unlocked state.
pub fn remove_vault_pin(password: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x83, Some(0x02), 26);
    poner(&mut p, 6, hasta(password, 20));
    cerrar(p)
}

/// The player closed an opened vault dialog.
pub fn vault_closed() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x82, None, 3);
    cerrar(p)
}

/// The player wants to move money from or to the vault storage.
pub fn vault_move_money_request(direction: u8, amount: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x81, None, 8);
    poner(&mut p, 3, &[direction]);
    poner(&mut p, 4, &amount.to_le_bytes());
    cerrar(p)
}

pub mod vault_money_move_direction {
    pub const INVENTORY_TO_VAULT: u8 = 0;
    pub const VAULT_TO_INVENTORY: u8 = 1;
}

/// When a player has the Lahap npc dialog open and wants to combine or disband jewel stacks.
pub fn lahap_jewel_mix_request(operation: u8, item: u8, mixing_stack_size: u8, unmixing_source_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBC, None, 7);
    poner(&mut p, 3, &[operation]);
    poner(&mut p, 4, &[item]);
    poner(&mut p, 5, &[mixing_stack_size]);
    poner(&mut p, 6, &[unmixing_source_slot]);
    cerrar(p)
}

pub mod mix_type {
    pub const MIX: u8 = 0;
    pub const UNMIX: u8 = 1;
}

pub mod stack_size {
    pub const TEN: u8 = 0;
    pub const TWENTY: u8 = 1;
    pub const THIRTY: u8 = 2;
}

pub mod item_type {
    pub const JEWEL_OF_BLESS: u8 = 0;
    pub const JEWEL_OF_SOUL: u8 = 1;
    pub const JEWEL_OF_LIFE: u8 = 2;
    pub const JEWEL_OF_CREATION: u8 = 3;
    pub const JEWEL_OF_GUARDIAN: u8 = 4;
    pub const GEMSTONE: u8 = 5;
    pub const JEWEL_OF_HARMONY: u8 = 6;
    pub const JEWEL_OF_CHAOS: u8 = 7;
    pub const LOWER_REFINE_STONE: u8 = 8;
    pub const HIGHER_REFINE_STONE: u8 = 9;
}

/// When the player opens the party menu in the game client.
pub fn party_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x42, None, 3);
    cerrar(p)
}

/// A party master wants to kick another player from his party, or when a player wants to kick himself from his party.
pub fn party_player_kick_request(player_index: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x43, None, 4);
    poner(&mut p, 3, &[player_index]);
    cerrar(p)
}

/// A party master wants to invite another player to his party.
pub fn party_invite_request(target_player_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x40, None, 5);
    poner(&mut p, 3, &target_player_id.to_be_bytes());
    cerrar(p)
}

/// A player was invited by another player to join a party and this player sent the response back.
pub fn party_invite_response(accepted: bool, requester_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x41, None, 6);
    poner_bits(&mut p, 3, u8::from(accepted), 1, 0);
    poner(&mut p, 4, &requester_id.to_be_bytes());
    cerrar(p)
}

/// A player wants to walk on the game map.
pub fn walk_request(source_x: u8, source_y: u8, step_count: u8, target_rotation: u8, directions: &[u8]) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD4, None, 6);
    poner(&mut p, 3, &[source_x]);
    poner(&mut p, 4, &[source_y]);
    poner_bits(&mut p, 5, step_count, 4, 0);
    poner_bits(&mut p, 5, target_rotation, 4, 4);
    p.extend_from_slice(directions);
    cerrar(p)
}

/// It's sent when the player performs specific skills.
pub fn instant_move_request(target_x: u8, target_y: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x15, None, 5);
    poner(&mut p, 3, &[target_x]);
    poner(&mut p, 4, &[target_y]);
    cerrar(p)
}

/// A player does any kind of animation.
pub fn animation_request(rotation: u8, animation_number: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x18, None, 5);
    poner(&mut p, 3, &[rotation]);
    poner(&mut p, 4, &[animation_number]);
    cerrar(p)
}

/// After a successful login or after the player decided to leave the game world to go back to the character selection screen.
pub fn request_character_list(language: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x00), 5);
    poner(&mut p, 4, &[language]);
    cerrar(p)
}

/// The game client is at the character selection screen and the player requests to add a new character.
pub fn create_character(name: &str, class: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x01), 15);
    poner(&mut p, 4, hasta(name, 10));
    poner_bits(&mut p, 14, class, 6, 2);
    cerrar(p)
}

/// The game client is at the character selection screen and the player requests to delete an existing character.
pub fn delete_character(name: &str, security_code: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x02), 34);
    poner(&mut p, 4, hasta(name, 10));
    poner(&mut p, 14, hasta(security_code, 20));
    cerrar(p)
}

/// The player selects a character to enter the game world on the character selection screen.
pub fn select_character(name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x03), 14);
    poner(&mut p, 4, hasta(name, 10));
    cerrar(p)
}

/// The player focuses (clicks on it) a character with which he plans to enter the game world on the character selection screen.
pub fn focus_character(name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x15), 14);
    poner(&mut p, 4, hasta(name, 10));
    cerrar(p)
}

/// The player decides to add a stat point to a specific stat type, by pressing a plus-button in the character info menu.
pub fn increase_character_stat_point(stat_type: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x06), 5);
    poner(&mut p, 4, &[stat_type]);
    cerrar(p)
}

/// The player bought or sold an item through his personal shop.
pub fn inventory_request() -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xF3, Some(0x10), 4);
    cerrar(p)
}

/// After the server sent a map change message and the client has initialized the game map visualization.
pub fn client_ready_after_map_change() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x12), 4);
    cerrar(p)
}

/// When leaving the game world with a character.
pub fn save_key_configuration(configuration: &[u8]) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x30), 4);
    p.extend_from_slice(configuration);
    cerrar(p)
}

/// The player wants to add or increase the level of a specific master skill of the master skill tree.
pub fn add_master_skill_point(skill_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x52), 8);
    poner(&mut p, 4, &skill_id.to_le_bytes());
    cerrar(p)
}

/// A player attacks a target without using a skill.
pub fn hit_request(target_id: u16, attack_animation: u8, looking_direction: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x11, None, 7);
    poner(&mut p, 3, &target_id.to_be_bytes());
    poner(&mut p, 5, &[attack_animation]);
    poner(&mut p, 6, &[looking_direction]);
    cerrar(p)
}

/// A player performs a skill with a target, e.g. attacking or buffing.
pub fn targeted_skill(skill_id: u16, target_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x19, None, 7);
    poner(&mut p, 3, &skill_id.to_be_bytes());
    poner(&mut p, 5, &target_id.to_be_bytes());
    cerrar(p)
}

/// A player cancels a specific magic effect of a skill, usually 'Infinity Arrow' and 'Wizardry Enhance'.
pub fn magic_effect_cancel_request(skill_id: u16, player_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x1B, None, 7);
    poner(&mut p, 3, &skill_id.to_be_bytes());
    poner(&mut p, 5, &player_id.to_be_bytes());
    cerrar(p)
}

/// A player is performing an skill which affects an area of the map.
pub fn area_skill(skill_id: u16, target_x: u8, target_y: u8, rotation: u8, extra_target_id: u16, animation_counter: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x1E, None, 13);
    poner(&mut p, 3, &skill_id.to_be_bytes());
    poner(&mut p, 5, &[target_x]);
    poner(&mut p, 6, &[target_y]);
    poner(&mut p, 7, &[rotation]);
    poner(&mut p, 10, &extra_target_id.to_be_bytes());
    poner(&mut p, 12, &[animation_counter]);
    cerrar(p)
}

/// An area skill was performed and the client decided to hit a target.
pub fn area_skill_hit(skill_id: u16, target_x: u8, target_y: u8, hit_counter: u8, target_count: u8, targets: &[u8]) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xDB, None, 9);
    poner(&mut p, 3, &skill_id.to_be_bytes());
    poner(&mut p, 5, &[target_x]);
    poner(&mut p, 6, &[target_y]);
    poner(&mut p, 7, &[hit_counter]);
    poner(&mut p, 8, &[target_count]);
    p.extend_from_slice(targets);
    cerrar(p)
}

/// A player performs a skill with a target, e.g. attacking or buffing.
pub fn rage_attack_request(skill_id: u16, target_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x4A, None, 8);
    poner(&mut p, 3, &skill_id.to_be_bytes());
    poner(&mut p, 6, &target_id.to_be_bytes());
    cerrar(p)
}

/// A player (rage fighter) performs the dark side skill on a target.
pub fn rage_attack_range_request(skill_id: u16, target_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x4B, None, 7);
    poner(&mut p, 3, &skill_id.to_be_bytes());
    poner(&mut p, 5, &target_id.to_be_bytes());
    cerrar(p)
}

/// The player wants to cancel the trade.
pub fn trade_cancel() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x3D, None, 3);
    cerrar(p)
}

/// The player presses the trade button.
pub fn trade_button_state_change(new_state: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x3C, None, 4);
    poner(&mut p, 3, &[new_state]);
    cerrar(p)
}

/// The player requests to open a trade with another player.
pub fn trade_request(player_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x36, None, 5);
    poner(&mut p, 3, &player_id.to_be_bytes());
    cerrar(p)
}

/// A requested player responded to a trade request of another player.
pub fn trade_request_response(trade_accepted: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x37, None, 4);
    poner_bits(&mut p, 3, u8::from(trade_accepted), 1, 0);
    cerrar(p)
}

/// A player requests to set an amount of money in the trade.
pub fn set_trade_money(amount: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x3A, None, 8);
    poner(&mut p, 4, &amount.to_le_bytes());
    cerrar(p)
}

/// A player requests to delete a letter.
pub fn letter_delete_request(letter_index: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xC8, None, 6);
    poner(&mut p, 4, &letter_index.to_le_bytes());
    cerrar(p)
}

/// The game client requests the current list of letters.
pub fn letter_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xC9, None, 3);
    cerrar(p)
}

/// A player wants to send a letter to another players character.
pub fn letter_send_request(letter_id: u32, receiver: &str, title: &str, rotation: u8, animation: u8, message_length: u16, message: &str) -> Vec<u8> {
    let mut p = cabecera(0xC4, 0xC5, None, 82);
    poner(&mut p, 4, &letter_id.to_le_bytes());
    poner(&mut p, 8, hasta(receiver, 10));
    poner(&mut p, 18, hasta(title, 60));
    poner(&mut p, 78, &[rotation]);
    poner(&mut p, 79, &[animation]);
    poner(&mut p, 80, &message_length.to_le_bytes());
    p.extend_from_slice(message.as_bytes());
    p.push(0);
    cerrar(p)
}

/// A player requests to read a specific letter of his letter list.
pub fn letter_read_request(letter_index: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xC7, None, 6);
    poner(&mut p, 4, &letter_index.to_le_bytes());
    cerrar(p)
}

/// A guild member wants to kick himself or a guild master wants to kick another player from its guild.
pub fn guild_kick_player_request(player_name: &str, security_code: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x53, None, 13);
    poner(&mut p, 3, hasta(player_name, 10));
    p.extend_from_slice(security_code.as_bytes());
    p.push(0);
    cerrar(p)
}

/// A player (non-guild member) requests to join a guild.
pub fn guild_join_request(guild_master_player_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x50, None, 5);
    poner(&mut p, 3, &guild_master_player_id.to_be_bytes());
    cerrar(p)
}

/// A guild master responded to a previously sent request.
pub fn guild_join_response(accepted: bool, requester_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x51, None, 6);
    poner_bits(&mut p, 3, u8::from(accepted), 1, 0);
    poner(&mut p, 4, &requester_id.to_be_bytes());
    cerrar(p)
}

/// A guild player opens its guild menu in the game client.
pub fn guild_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x52, None, 3);
    cerrar(p)
}

/// When a player wants to create a guild.
pub fn guild_create_request(guild_name: &str, guild_emblem: &[u8; 32]) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x55, None, 44);
    poner(&mut p, 4, hasta(guild_name, 8));
    poner(&mut p, 12, guild_emblem);
    cerrar(p)
}

/// The player has the dialog of the guild master NPC opened and decided about its next step.
pub fn guild_master_answer(show_creation_dialog: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x54, None, 4);
    poner_bits(&mut p, 3, u8::from(show_creation_dialog), 1, 0);
    cerrar(p)
}

/// The player has the dialog of the guild creation dialog opened and decided against creating a guild.
pub fn cancel_guild_creation() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x57, None, 3);
    cerrar(p)
}

/// A guild master requested a guild war against another guild.
pub fn guild_war_response(accepted: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x61, None, 4);
    poner_bits(&mut p, 3, u8::from(accepted), 1, 0);
    cerrar(p)
}

/// A player gets another player into view range which is in a guild, and the guild identifier is unknown (=not cached yet by previous requests) to him.
pub fn guild_info_request(guild_id: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x66, None, 8);
    poner(&mut p, 4, &guild_id.to_le_bytes());
    cerrar(p)
}

/// A guild master wants to change the role of a guild member.
pub fn guild_role_assign_request(type_: u8, role: u8, player_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xE1, None, 15);
    poner(&mut p, 3, &[type_]);
    poner(&mut p, 4, &[role]);
    poner(&mut p, 5, hasta(player_name, 10));
    cerrar(p)
}

/// A guild master wants to change the type of its guild. Didn't find any place in the client where this is sent.
pub fn guild_type_change_request(guild_type: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xE2, None, 4);
    poner(&mut p, 3, &[guild_type]);
    cerrar(p)
}

/// A guild master sends a request to another guild master about changing the relationship between their guilds.
pub fn guild_relationship_change_request(relationship_type: u8, request_type: u8, target_player_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xE5, None, 7);
    poner(&mut p, 3, &[relationship_type]);
    poner(&mut p, 4, &[request_type]);
    poner(&mut p, 5, &target_player_id.to_be_bytes());
    cerrar(p)
}

/// A guild master answered the request to another guild master about changing the relationship between their guilds.
pub fn guild_relationship_change_response(relationship_type: u8, request_type: u8, response: bool, target_player_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xE6, None, 8);
    poner(&mut p, 3, &[relationship_type]);
    poner(&mut p, 4, &[request_type]);
    poner_bits(&mut p, 5, u8::from(response), 1, 0);
    poner(&mut p, 6, &target_player_id.to_be_bytes());
    cerrar(p)
}

/// The player opens the alliance list dialog.
pub fn request_alliance_list() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xE9, None, 3);
    cerrar(p)
}

/// An alliance guild master wants to remove a guild from the alliance.
pub fn remove_alliance_guild_request(guild_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xEB, Some(0x01), 12);
    poner(&mut p, 4, hasta(guild_name, 8));
    cerrar(p)
}

/// After the server sent a ping request.
pub fn ping_response() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x71, None, 3);
    cerrar(p)
}

/// A player wants to repair an item of his inventory, either himself or with the usage of an NPC.
pub fn item_repair(inventory_item_slot: u8, is_self_repair: bool) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x34, None, 5);
    poner(&mut p, 3, &[inventory_item_slot]);
    poner_bits(&mut p, 4, u8::from(is_self_repair), 1, 0);
    cerrar(p)
}

/// The player has the dialog of the chaos machine open and decided to mix (craft) the items which he put into the chaos machine dialog.
pub fn chaos_machine_mix_request(mix_type: u8, socket_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x86, None, 5);
    poner(&mut p, 3, &[mix_type]);
    poner(&mut p, 4, &[socket_slot]);
    cerrar(p)
}

pub mod chaos_machine_mix_type {
    pub const CHAOS_WEAPON: u8 = 1;
    pub const UPGRADE_ITEM_LEVEL_TO10: u8 = 3;
    pub const UPGRADE_ITEM_LEVEL_TO11: u8 = 4;
    pub const UPGRADE_ITEM_LEVEL_TO12: u8 = 22;
    pub const UPGRADE_ITEM_LEVEL_TO13: u8 = 23;
    pub const UPGRADE_ITEM_LEVEL_TO14: u8 = 49;
    pub const UPGRADE_ITEM_LEVEL_TO15: u8 = 50;
    pub const FRUIT_CREATION: u8 = 6;
    pub const GEMSTONE_REFINERY: u8 = 41;
    pub const POTION_OF_BLESS: u8 = 15;
    pub const POTION_OF_SOUL: u8 = 16;
}

/// The player has the dialog of the chaos machine open and decided to mix (craft) the items which he put into the chaos machine dialog. It's sent instead of ChaosMachineMixRequest by clients which know crafting numbers above 255.
pub fn chaos_machine_mix_request_extended(mix_number: u16, socket_slot: u8, run_count: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x86, None, 7);
    poner(&mut p, 3, &mix_number.to_le_bytes());
    poner(&mut p, 5, &[socket_slot]);
    poner(&mut p, 6, &[run_count]);
    cerrar(p)
}

/// A player closes the dialog which was opened by an interaction with the chaos machine goblin.
pub fn crafting_dialog_close_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x87, None, 3);
    cerrar(p)
}

/// The client requests the current friend list.
pub fn friend_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xC0, None, 3);
    cerrar(p)
}

/// A player wants to add another players character into his friend list of the messenger.
pub fn friend_add_request(friend_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xC1, None, 13);
    poner(&mut p, 3, hasta(friend_name, 10));
    cerrar(p)
}

/// A player wants to delete another players character from his friend list of the messenger.
pub fn friend_delete(friend_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xC3, None, 13);
    poner(&mut p, 3, hasta(friend_name, 10));
    cerrar(p)
}

/// A player wants to open a chat with another player of his friend list.
pub fn chat_room_create_request(friend_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xCA, None, 13);
    poner(&mut p, 3, hasta(friend_name, 10));
    cerrar(p)
}

/// A player received a friend request from another player and responded to it.
pub fn friend_add_response(accepted: bool, friend_requester_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xC2, None, 14);
    poner_bits(&mut p, 3, u8::from(accepted), 1, 0);
    poner(&mut p, 4, hasta(friend_requester_name, 10));
    cerrar(p)
}

/// A player wants to set himself on- or offline.
pub fn set_friend_online_state(online_state: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xC4, None, 4);
    poner_bits(&mut p, 3, u8::from(online_state), 1, 0);
    cerrar(p)
}

/// A player wants to invite additional players from his friend list to an existing chat room.
pub fn chat_room_invitation_request(friend_name: &str, room_id: u16, request_id: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xCB, None, 20);
    poner(&mut p, 3, hasta(friend_name, 10));
    poner(&mut p, 14, &room_id.to_le_bytes());
    poner(&mut p, 16, &request_id.to_le_bytes());
    cerrar(p)
}

/// After the player entered the game world with a character.
pub fn legacy_quest_state_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xA0, None, 3);
    cerrar(p)
}

/// The player wants to change the state of a quest, e.g. to start or to finish a quest.
pub fn legacy_quest_state_set_request(quest_number: u8, new_state: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xA2, None, 5);
    poner(&mut p, 3, &[quest_number]);
    poner(&mut p, 4, &[new_state]);
    cerrar(p)
}

/// The player wants to command its equipped pet (raven).
pub fn pet_command_request(pet_type: u8, command_mode: u8, target_id: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xA7, None, 7);
    poner(&mut p, 3, &[pet_type]);
    poner(&mut p, 4, &[command_mode]);
    poner(&mut p, 5, &target_id.to_be_bytes());
    cerrar(p)
}

/// The player hovers over a pet. The client sends this request to retrieve information (level, experience) of the pet (dark raven, horse).
pub fn pet_info_request(pet: u8, storage: u8, item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xA9, None, 6);
    poner(&mut p, 3, &[pet]);
    poner(&mut p, 4, &[storage]);
    poner(&mut p, 5, &[item_slot]);
    cerrar(p)
}

/// The client has the NPC dialog for the illusion temple opened, and wants to enter the event map.
pub fn illusion_temple_enter_request(map_number: u8, item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x00), 6);
    poner(&mut p, 4, &[map_number]);
    poner(&mut p, 5, &[item_slot]);
    cerrar(p)
}

/// The player is in the illusion temple event and wants to perform a special skill (210 - 213), Order of Protection, Restraint, Tracking or Weaken.
pub fn illusion_temple_skill_request(skill_number: u16, target_object_index: u16, distance: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x02), 9);
    poner(&mut p, 4, &skill_number.to_be_bytes());
    poner(&mut p, 6, &target_object_index.to_be_bytes());
    poner(&mut p, 8, &[distance]);
    cerrar(p)
}

/// The player requests the reward of the event.
pub fn illusion_temple_reward_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x05), 4);
    cerrar(p)
}

/// The player has the lucky coin dialog open and requests the current count of the registered coins.
pub fn lucky_coin_count_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x0B), 4);
    cerrar(p)
}

/// The player has the lucky coin dialog open and requests to register one lucky coin, which is in his inventory.
pub fn lucky_coin_registration_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x0C), 4);
    cerrar(p)
}

/// The player has the lucky coin dialog open and requests an exchange for the specified number of registered coins.
pub fn lucky_coin_exchange_request(coin_count: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x0D), 8);
    poner(&mut p, 4, &coin_count.to_le_bytes());
    cerrar(p)
}

/// The player wants to enter the doppelganger event.
pub fn doppelganger_enter_request(ticket_item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x0E), 5);
    poner(&mut p, 4, &[ticket_item_slot]);
    cerrar(p)
}

/// The player wants to enter the market place map.
pub fn enter_market_place_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x17), 4);
    cerrar(p)
}

/// The client clicked on MU Helper play or pause button.
pub fn mu_helper_status_change_request(pause_status: bool) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x51), 5);
    poner_bits(&mut p, 4, u8::from(pause_status), 1, 0);
    cerrar(p)
}

/// The client want to save current MU Helper data.
pub fn mu_helper_save_data_request(helper_data: &[u8; 257]) -> Vec<u8> {
    let mut p = cabecera(0xC2, 0xAE, None, 261);
    poner(&mut p, 4, helper_data);
    cerrar(p)
}

/// The client opened an quest NPC dialog and selected an available quests.
pub fn quest_select_request(quest_number: u16, quest_group: u16, selected_text_index: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x0A), 9);
    poner(&mut p, 4, &quest_number.to_le_bytes());
    poner(&mut p, 6, &quest_group.to_le_bytes());
    poner(&mut p, 8, &[selected_text_index]);
    cerrar(p)
}

/// After the server started a quest (and sent a F60B message) the game client requests to proceed with the quest.
pub fn quest_proceed_request(quest_number: u16, quest_group: u16, proceed_action: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x0B), 9);
    poner(&mut p, 4, &quest_number.to_le_bytes());
    poner(&mut p, 6, &quest_group.to_le_bytes());
    poner(&mut p, 8, &[proceed_action]);
    cerrar(p)
}

pub mod quest_proceed_action {
    pub const UNDEFINED: u8 = 0;
    pub const ACCEPT_QUEST: u8 = 1;
    pub const REFUSE_QUEST: u8 = 2;
}

/// The game client requests to complete an active quest.
pub fn quest_completion_request(quest_number: u16, quest_group: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x0D), 8);
    poner(&mut p, 4, &quest_number.to_le_bytes());
    poner(&mut p, 6, &quest_group.to_le_bytes());
    cerrar(p)
}

/// The game client requests to cancel an active quest.
pub fn quest_cancel_request(quest_number: u16, quest_group: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x0F), 8);
    poner(&mut p, 4, &quest_number.to_le_bytes());
    poner(&mut p, 6, &quest_group.to_le_bytes());
    cerrar(p)
}

/// The game client requests to complete a client action, e.g. completing a tutorial.
pub fn quest_client_action_request(quest_number: u16, quest_group: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x10), 8);
    poner(&mut p, 4, &quest_number.to_le_bytes());
    poner(&mut p, 6, &quest_group.to_le_bytes());
    cerrar(p)
}

/// The clients requests the states of all quests, usually after entering the game.
pub fn active_quest_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x1A), 4);
    cerrar(p)
}

/// The game client requests the state of a specific active quests.
pub fn quest_state_request(quest_number: u16, quest_group: u16) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x1B), 8);
    poner(&mut p, 4, &quest_number.to_le_bytes());
    poner(&mut p, 6, &quest_group.to_le_bytes());
    cerrar(p)
}

/// The game client requests the list of event quests, usually after entering the game.
pub fn event_quest_state_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x21), 4);
    cerrar(p)
}

/// The client opened an quest NPC dialog and requests a list of available quests.
pub fn available_quests_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x30), 4);
    cerrar(p)
}

/// The game client requests to get a buff from the currently interacting quest npc. As far as we know, only the Elf Soldier NPC offers such a buff until a certain character level (150 or 220).
pub fn npc_buff_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF6, Some(0x31), 4);
    cerrar(p)
}

/// The player wants to enter the empire guardian event due an npc dialog.
pub fn enter_empire_guardian_event(item_slot: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF7, Some(0x01), 5);
    poner(&mut p, 4, &[item_slot]);
    cerrar(p)
}

/// The player has opened one of the gens NPCs and requests to join it.
pub fn gens_join_request(gens_type: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF8, Some(0x01), 5);
    poner(&mut p, 4, &[gens_type]);
    cerrar(p)
}

/// The player wants to leave the current gens.
pub fn gens_leave_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF8, Some(0x03), 4);
    cerrar(p)
}

/// The game client requests to get a reward from the gens npc.
pub fn gens_reward_request(gens_type: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF8, Some(0x09), 5);
    poner(&mut p, 4, &[gens_type]);
    cerrar(p)
}

/// The game client requests information about the current gens ranking.
pub fn gens_ranking_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF8, Some(0x0B), 4);
    cerrar(p)
}

/// The player requests to enter the devil square through the Charon NPC.
pub fn devil_square_enter_request(square_level: u8, ticket_item_inventory_index: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x90, None, 5);
    poner(&mut p, 3, &[square_level]);
    poner(&mut p, 4, &[ticket_item_inventory_index]);
    cerrar(p)
}

/// The player requests to get the remaining time of the currently entered event.
pub fn mini_game_opening_state_request(event_type: u8, event_level: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x91, None, 5);
    poner(&mut p, 3, &[event_type]);
    poner(&mut p, 4, &[event_level]);
    cerrar(p)
}

/// The player registers an event item at an NPC, usually the golden archer.
pub fn event_chip_registration_request(type_: u8, item_index: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x95, None, 5);
    poner(&mut p, 3, &[type_]);
    poner(&mut p, 4, &[item_index]);
    cerrar(p)
}

/// The player requests information about the Muto number. Unused.
pub fn muto_number_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x96, None, 3);
    cerrar(p)
}

/// The player requests to close the event chip dialog.
pub fn event_chip_exit_dialog() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x97, None, 3);
    cerrar(p)
}

/// The player requests to exchange the event chips to something else.
pub fn event_chip_exchange_request(type_: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x98, None, 4);
    poner(&mut p, 3, &[type_]);
    cerrar(p)
}

/// Unknown?
pub fn server_immigration_request(security_code: &str) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x99, None, 3);
    p.extend_from_slice(security_code.as_bytes());
    p.push(0);
    cerrar(p)
}

/// The player requests to redeem a coupon code (lucky number) which is 12 alphanumeric digits long.
pub fn lucky_number_request(serial1: &str, serial2: &str, serial3: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x9D, None, 18);
    poner(&mut p, 3, hasta(serial1, 4));
    poner(&mut p, 8, hasta(serial2, 4));
    poner(&mut p, 13, hasta(serial3, 4));
    cerrar(p)
}

/// The player requests to enter the blood castle through the Archangel Messenger NPC.
pub fn blood_castle_enter_request(castle_level: u8, ticket_item_inventory_index: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x9A, None, 5);
    poner(&mut p, 3, &[castle_level]);
    poner(&mut p, 4, &[ticket_item_inventory_index]);
    cerrar(p)
}

/// The player requests to get the entering count of the specified mini game.
pub fn mini_game_event_count_request(mini_game: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x9F, None, 4);
    poner(&mut p, 3, &[mini_game]);
    cerrar(p)
}

/// The player requests to enter the chaos castle by using the 'Armor of Guardsman' item.
pub fn chaos_castle_enter_request(castle_level: u8, ticket_item_inventory_index: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xAF, Some(0x01), 6);
    poner(&mut p, 4, &[castle_level]);
    poner(&mut p, 5, &[ticket_item_inventory_index]);
    cerrar(p)
}

/// The game client noticed, that the coordinates of the player is not on the ground anymore. It requests to set the specified coordinates.
pub fn chaos_castle_position_set(position_x: u8, position_y: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xAF, Some(0x02), 6);
    poner(&mut p, 4, &[position_x]);
    poner(&mut p, 5, &[position_y]);
    cerrar(p)
}

/// The player requests to start a duel with another player.
pub fn duel_start_request(player_id: u16, player_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xAA, Some(0x01), 16);
    poner(&mut p, 4, &player_id.to_be_bytes());
    poner(&mut p, 6, hasta(player_name, 10));
    cerrar(p)
}

/// A player requested to start a duel with the sending player.
pub fn duel_start_response(response: bool, player_id: u16, player_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xAA, Some(0x02), 17);
    poner_bits(&mut p, 4, u8::from(response), 1, 0);
    poner(&mut p, 5, &player_id.to_be_bytes());
    poner(&mut p, 7, hasta(player_name, 10));
    cerrar(p)
}

/// A player requested to stop the duel.
pub fn duel_stop_request() -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xAA, Some(0x03), 4);
    cerrar(p)
}

/// A player requested to join the duel as a spectator.
pub fn duel_channel_join_request(channel_id: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xAA, Some(0x07), 5);
    poner(&mut p, 4, &[channel_id]);
    cerrar(p)
}

/// A player requested to quit the duel as a spectator.
pub fn duel_channel_quit_request(channel_id: u8) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xAA, Some(0x09), 5);
    poner(&mut p, 4, &[channel_id]);
    cerrar(p)
}

/// The player requests to start a duel with another player. The clients before Season 4 send this packet, which has no sub code, instead of the DuelStartRequest.
pub fn duel_start_request_season3(player_id: u16, player_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xAA, None, 15);
    poner(&mut p, 3, &player_id.to_be_bytes());
    poner(&mut p, 5, hasta(player_name, 10));
    cerrar(p)
}

/// A player requested to stop the duel. The clients before Season 4 send this packet instead of the DuelStopRequest.
pub fn duel_stop_request_season3() -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xAB, None, 3);
    cerrar(p)
}

/// A player requested to start a duel with the sending player. The clients before Season 4 send this packet instead of the DuelStartResponse.
pub fn duel_start_response_season3(response: bool, player_id: u16, player_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0xAC, None, 16);
    poner_bits(&mut p, 3, u8::from(response), 1, 0);
    poner(&mut p, 4, &player_id.to_be_bytes());
    poner(&mut p, 6, hasta(player_name, 10));
    cerrar(p)
}

/// A client which supports a user interface for chat commands requests the list of commands which are available to the player. It's usually sent after the character entered the game world.
pub fn chat_command_list_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF5, Some(0x00), 4);
    cerrar(p)
}

/// A client which supports the Discord integration requests how the server is connected to Discord. It's usually sent after the character entered the game world, and again when the player opens a Discord dialog. By sending it, the client also announces that it understands the ExternalChatMessage.
pub fn discord_integration_info_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF5, Some(0x02), 4);
    cerrar(p)
}

/// The player wants to link the account to a Discord user, e.g. with a button of a Discord dialog.
pub fn discord_link_code_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF5, Some(0x04), 4);
    cerrar(p)
}

/// The player wants to remove the link of the account to a Discord user.
pub fn discord_unlink_request() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF5, Some(0x06), 4);
    cerrar(p)
}

/// The client measures the time a message needs to the server and back, e.g. to show the player's ping.
pub fn round_trip_request(token: u32) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF5, Some(0x0C), 8);
    poner(&mut p, 4, &token.to_le_bytes());
    cerrar(p)
}

/// The player wants to rename a character in the character selection.
pub fn character_rename_request(old_name: &str, new_name: &str) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF3, Some(0x16), 24);
    poner(&mut p, 4, hasta(old_name, 10));
    poner(&mut p, 14, hasta(new_name, 10));
    cerrar(p)
}

/// The player (un)equips an item which is used inside the inventory.
pub fn inventory_item_equip_request(inventory_slot: u8, value: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xBF, Some(0x20), 6);
    poner(&mut p, 4, &[inventory_slot]);
    poner(&mut p, 5, &[value]);
    cerrar(p)
}

/// Sent by the 1.04d client; its purpose is not identified yet.
pub fn request_d000() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xD0, Some(0x00), 4);
    cerrar(p)
}

/// Sent when the player confirms the game server channel message box.
pub fn game_server_channel_request(value: u8) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0xF1, Some(0x06), 5);
    poner(&mut p, 4, &[value]);
    cerrar(p)
}

/// The client answers the GameGuardAuthRequest (C3 73).
pub fn game_guard_auth_response(data: &[u8; 16]) -> Vec<u8> {
    let mut p = cabecera(0xC3, 0x73, Some(0x00), 20);
    poner(&mut p, 4, data);
    cerrar(p)
}

}

pub mod juego {
use super::super::campos::*;

pub mod gens_type {
    pub const UNDEFINED: u8 = 0;
    pub const DUPRIAN: u8 = 1;
    pub const VANERT: u8 = 2;
}

pub mod guild_member_role {
    pub const NORMAL_MEMBER: u8 = 0;
    pub const BATTLE_MASTER: u8 = 32;
    pub const ASSISTANT_MASTER: u8 = 64;
    pub const GUILD_MASTER: u8 = 128;
    pub const UNDEFINED: u8 = 255;
}

pub mod guild_war_type {
    pub const NORMAL: u8 = 0;
    pub const SOCCER: u8 = 1;
}

pub mod guild_relationship_type {
    pub const UNDEFINED: u8 = 0;
    pub const ALLIANCE: u8 = 1;
    pub const HOSTILITY: u8 = 2;
}

pub mod guild_relationship_request_type {
    pub const UNDEFINED: u8 = 0;
    pub const JOIN: u8 = 1;
    pub const LEAVE: u8 = 2;
}

pub mod character_status {
    pub const NORMAL: u8 = 0;
    pub const BANNED: u8 = 1;
    pub const GAME_MASTER: u8 = 32;
}

pub mod condition_type {
    pub const NONE: u8 = 0;
    pub const MONSTER_KILLS: u8 = 1;
    pub const SKILL: u8 = 2;
    pub const ITEM: u8 = 4;
    pub const LEVEL: u8 = 8;
    pub const CLIENT_ACTION: u8 = 16;
    pub const REQUEST_BUFF: u8 = 32;
    pub const EVENT_MAP_PLAYER_KILLS: u8 = 64;
    pub const EVENT_MAP_MONSTER_KILLS: u8 = 65;
    pub const BLOOD_CASTLE_GATE: u8 = 66;
    pub const WIN_BLOOD_CASTLE: i32 = 256;
    pub const WIN_CHAOS_CASTLE: i32 = 257;
    pub const WIN_DEVIL_SQUARE: i32 = 258;
    pub const WIN_ILLUSION_TEMPLE: i32 = 259;
    pub const DEVIL_SQUARE_POINTS: i32 = 260;
    pub const MONEY: i32 = 261;
    pub const PVP_POINTS: i32 = 262;
    pub const NPC_TALK: i32 = 263;
}

pub mod condition_type_extended {
    pub const NONE: u8 = 0;
    pub const MONSTER_KILLS: u8 = 1;
    pub const SKILL: u8 = 2;
    pub const ITEM: u8 = 3;
    pub const LEVEL: u8 = 4;
    pub const CLIENT_ACTION: u8 = 5;
    pub const REQUEST_BUFF: u8 = 6;
    pub const EVENT_MAP_PLAYER_KILLS: u8 = 7;
    pub const EVENT_MAP_MONSTER_KILLS: u8 = 8;
    pub const BLOOD_CASTLE_GATE: u8 = 9;
    pub const WIN_BLOOD_CASTLE: u8 = 10;
    pub const WIN_CHAOS_CASTLE: u8 = 11;
    pub const WIN_DEVIL_SQUARE: u8 = 12;
    pub const WIN_ILLUSION_TEMPLE: u8 = 13;
    pub const DEVIL_SQUARE_POINTS: u8 = 14;
    pub const MONEY: u8 = 15;
    pub const PVP_POINTS: u8 = 16;
    pub const NPC_TALK: u8 = 17;
}

pub mod reward_type {
    pub const NONE: u8 = 0;
    pub const EXPERIENCE: u8 = 1;
    pub const MONEY: u8 = 2;
    pub const ITEM: u8 = 4;
    pub const GENS_CONTRIBUTION: u8 = 16;
    pub const RANDOM: u8 = 32;
}

pub mod socket_option {
    pub const FIRE_ATTACK_WIZ_BY_LEVEL_INCREASE: u8 = 0;
    pub const FIRE_ATTACK_SPEED_INCREASE: u8 = 1;
    pub const FIRE_MAX_DMG_INCREASE: u8 = 2;
    pub const FIRE_MIN_DMG_INCREASE: u8 = 3;
    pub const FIRE_ATTACK_WIZ_INCREASE: u8 = 4;
    pub const FIRE_AG_COST_DECREASE: u8 = 5;
    pub const WATER_BLOCK_RATE_INCREASE: u8 = 10;
    pub const WATER_DEFENSE_INCREASE: u8 = 11;
    pub const WATER_SHIELD_PROTECTION_INCREASE: u8 = 12;
    pub const WATER_DAMAGE_REDUCTION4: u8 = 13;
    pub const WATER_DAMAGE_REDUCTION5: u8 = 14;
    pub const ICE_LIFE_INCREASE: u8 = 16;
    pub const ICE_MANA_INCREASE: u8 = 17;
    pub const ICE_SKILL_ATTACK_INCREASE: u8 = 18;
    pub const ICE_ATTACK_RATE_INCREASE: u8 = 19;
    pub const ICE_DURABILITY_INCREASE: u8 = 20;
    pub const WIND_AUTO_LIFE_RECOVERY_INCREASE: u8 = 21;
    pub const WIND_MAX_HEALTH_INCREASE: u8 = 22;
    pub const WIND_MAX_MANA_INCREASE: u8 = 23;
    pub const WIND_AUTO_MANA_RECOVER_INCREASE: u8 = 24;
    pub const WIND_MAX_AG_INCREASE: u8 = 25;
    pub const WIND_AUTO_AG_RECOVER_INCREASE: u8 = 26;
    pub const LIGHTNING_EXC_DMG_INCREASE: u8 = 29;
    pub const LIGHTNING_EXC_DMG_RATE_INCREASE: u8 = 30;
    pub const LIGHTNING_CRIT_DMG_INCREASE: u8 = 31;
    pub const LIGHTNING_CRIT_DMG_RATE_INCREASE: u8 = 32;
    pub const EARTH_HEALH_INCREASE: u8 = 36;
    pub const EMPTY_SOCKET: u8 = 254;
    pub const NO_SOCKET: u8 = 255;
}

pub mod character_creation_unlock_flags {
    pub const NONE: u8 = 0;
    pub const SUMMONER: u8 = 1;
    pub const DARK_LORD: u8 = 2;
    pub const MAGIC_GLADIATOR: u8 = 4;
    pub const RAGE_FIGHTER: u8 = 8;
}

pub mod damage_kind {
    pub const NORMAL_RED: u8 = 0;
    pub const IGNORE_DEFENSE_CYAN: u8 = 1;
    pub const EXCELLENT_LIGHT_GREEN: u8 = 2;
    pub const CRITICAL_BLUE: u8 = 3;
    pub const REFLECTED_LIGHT_PINK: u8 = 4;
    pub const POISON_DARK_GREEN: u8 = 5;
    pub const BLEED_DARK_PINK: u8 = 6;
    pub const WHITE: u8 = 7;
}

pub mod chat_command_parameter_type {
    pub const TEXT: u8 = 0;
    pub const NUMBER: u8 = 1;
    pub const BOOLEAN: u8 = 2;
}

pub mod chat_command_value_reference {
    pub const NONE: u8 = 0;
    pub const CHARACTER_NAME: u8 = 1;
    pub const ACCOUNT_NAME: u8 = 2;
    pub const GUILD_NAME: u8 = 3;
    pub const MAP: u8 = 4;
    pub const MAP_COORDINATE_X: u8 = 5;
    pub const MAP_COORDINATE_Y: u8 = 6;
    pub const ITEM_GROUP: u8 = 7;
    pub const ITEM_NUMBER: u8 = 8;
    pub const MONSTER_NUMBER: u8 = 9;
    pub const OBJECT_ID: u8 = 10;
    pub const SKILL_NUMBER: u8 = 11;
    pub const LANGUAGE_ISO_CODE: u8 = 12;
}

pub mod castle_siege_state {
    pub const IDLE1: u8 = 0;
    pub const REGISTER_GUILD: u8 = 1;
    pub const IDLE2: u8 = 2;
    pub const REGISTER_MARK: u8 = 3;
    pub const IDLE3: u8 = 4;
    pub const NOTIFY: u8 = 5;
    pub const READY: u8 = 6;
    pub const START: u8 = 7;
    pub const END: u8 = 8;
    pub const END_CYCLE: u8 = 9;
}

pub mod castle_siege_tax_type {
    pub const UNDEFINED: u8 = 0;
    pub const CHAOS_MACHINE: u8 = 1;
    pub const STORE: u8 = 2;
    pub const HUNTING_ZONE_ENTRANCE_FEE: u8 = 3;
}

pub mod castle_siege_crown_switch_state_type {
    pub const RELEASED: u8 = 0;
    pub const OCCUPIED_BY_CURRENT_PLAYER: u8 = 1;
    pub const OCCUPIED_BY_OTHER_PLAYER: u8 = 2;
}

pub mod castle_siege_crown_access_state_type {
    pub const STARTED: u8 = 0;
    pub const SUCCEEDED: u8 = 1;
    pub const FAILED: u8 = 2;
    pub const OCCUPIED_BY_OTHER_PLAYER: u8 = 3;
    pub const OCCUPIED_BY_OTHER_SIDE: u8 = 4;
}

pub mod castle_siege_crown_state {
    pub const ACCESSIBLE: u8 = 0;
    pub const PROTECTED: u8 = 1;
    pub const REGISTRATION_SUCCEEDED: u8 = 2;
}

pub mod castle_siege_battle_process_state {
    pub const CROWN_REGISTRATION_STARTED: u8 = 0;
    pub const CROWN_REGISTRATION_SUCCEEDED: u8 = 1;
}

pub mod castle_siege_join_side {
    pub const NONE: u8 = 0;
    pub const DEFENSE: u8 = 1;
    pub const ATTACK1: u8 = 2;
    pub const ATTACK2: u8 = 3;
    pub const ATTACK3: u8 = 4;
}

pub mod castle_siege_guild_command_type {
    pub const ATTACK: u8 = 0;
    pub const DEFEND: u8 = 1;
    pub const WAIT: u8 = 2;
}

pub mod castle_siege_machine_type {
    pub const ATTACK: u8 = 1;
    pub const DEFENSE: u8 = 2;
}

pub mod castle_siege_mini_map_npc_type {
    pub const GATE: u8 = 0;
    pub const GUARDIAN_STATUE: u8 = 1;
}

/// La estructura `PlayerShopItem`, comun a varios mensajes.
#[derive(Clone, Copy)]
pub struct PlayerShopItem<'a>(&'a [u8]);

impl<'a> PlayerShopItem<'a> {
    pub fn item_slot(&self) -> u8 { byte(self.0, 0) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 1, 12) }
    pub fn price(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
}


/// La estructura `QuestIdentification`, comun a varios mensajes.
#[derive(Clone, Copy)]
pub struct QuestIdentification<'a>(&'a [u8]);

impl<'a> QuestIdentification<'a> {
    pub fn number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
    pub fn group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 2)) }
}


/// La estructura `QuestCondition`, comun a varios mensajes.
#[derive(Clone, Copy)]
pub struct QuestCondition<'a>(&'a [u8]);

impl<'a> QuestCondition<'a> {
    pub fn type_(&self) -> u8 { byte(self.0, 0) }
    pub fn requirement_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn required_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 6)) }
    pub fn current_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 10)) }
    pub fn required_item_data(&self) -> &'a [u8] { parte(self.0, 14, 12) }
}


/// La estructura `QuestReward`, comun a varios mensajes.
#[derive(Clone, Copy)]
pub struct QuestReward<'a>(&'a [u8]);

impl<'a> QuestReward<'a> {
    pub fn type_(&self) -> u8 { byte(self.0, 0) }
    pub fn reward_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn reward_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 6)) }
    pub fn rewarded_item_data(&self) -> &'a [u8] { parte(self.0, 10, 12) }
}


/// La estructura `QuestConditionExtended`, comun a varios mensajes.
#[derive(Clone, Copy)]
pub struct QuestConditionExtended<'a>(&'a [u8]);

impl<'a> QuestConditionExtended<'a> {
    pub fn type_(&self) -> u8 { byte(self.0, 0) }
    pub fn requirement_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 2)) }
    pub fn required_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn current_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn required_item_data(&self) -> &'a [u8] { parte(self.0, 12, 15) }
}


/// La estructura `QuestRewardExtended`, comun a varios mensajes.
#[derive(Clone, Copy)]
pub struct QuestRewardExtended<'a>(&'a [u8]);

impl<'a> QuestRewardExtended<'a> {
    pub fn type_(&self) -> u8 { byte(self.0, 0) }
    pub fn reward_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 2)) }
    pub fn reward_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn rewarded_item_data(&self) -> &'a [u8] { parte(self.0, 8, 15) }
}


/// After a game client has connected to the game.
#[derive(Clone, Copy)]
pub struct GameServerEntered<'a>(&'a [u8]);

impl<'a> GameServerEntered<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF1, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn version_string(&self) -> String { texto(self.0, 7, 5) }
    pub fn version(&self) -> &'a [u8] { parte(self.0, 7, 5) }
}


/// A magic effect was added or removed to the own or another player.
#[derive(Clone, Copy)]
pub struct MagicEffectStatus<'a>(&'a [u8]);

impl<'a> MagicEffectStatus<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x07, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_active(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn effect_id(&self) -> u8 { byte(self.0, 6) }
}


/// A magic effect was added to the own player, or its time or values changed (a recast or a shortened duration).
#[derive(Clone, Copy)]
pub struct MagicEffectStatusExtended<'a>(&'a [u8]);

impl<'a> MagicEffectStatusExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x07, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_active(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn effect_id(&self) -> u8 { byte(self.0, 6) }
    pub fn remaining_seconds(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 7)) }
    pub fn value_count(&self) -> u8 { byte(self.0, 11) }
    pub fn values(&self) -> impl Iterator<Item = MagicEffectStatusExtendedEffectValue<'a>> + use<'a> { parte(self.0, 12, usize::MAX).as_chunks::<21>().0.iter().take(usize::from(self.value_count())).map(|e| MagicEffectStatusExtendedEffectValue(e)) }
}

/// Un elemento de [`MagicEffectStatusExtended`].
#[derive(Clone, Copy)]
pub struct MagicEffectStatusExtendedEffectValue<'a>(&'a [u8]);

impl<'a> MagicEffectStatusExtendedEffectValue<'a> {
    pub fn attribute_id(&self) -> &'a [u8] { parte(self.0, 0, 16) }
    pub fn kind(&self) -> u8 { byte(self.0, 16) }
    pub fn value(&self) -> f32 { f32::from_le_bytes(trozo(self.0, 17)) }
}


pub mod value_kind {
    pub const ADD_RAW: u8 = 0;
    pub const MULTIPLICATE: u8 = 1;
    pub const ADD_FINAL: u8 = 2;
    pub const MAXIMUM: u8 = 3;
}

/// The weather on the current map has been changed or the player entered the map.
#[derive(Clone, Copy)]
pub struct WeatherStatusUpdate<'a>(&'a [u8]);

impl<'a> WeatherStatusUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x0F, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn weather(&self) -> u8 { bits(self.0, 3, 4, 4) }
    pub fn variation(&self) -> u8 { bits(self.0, 3, 4, 0) }
}


/// One or more character got into the observed scope of the player.
#[derive(Clone, Copy)]
pub struct AddCharacterToScopeExtended<'a>(&'a [u8]);

impl<'a> AddCharacterToScopeExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x12, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 26 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn current_position_x(&self) -> u8 { byte(self.0, 6) }
    pub fn current_position_y(&self) -> u8 { byte(self.0, 7) }
    pub fn target_position_x(&self) -> u8 { byte(self.0, 8) }
    pub fn target_position_y(&self) -> u8 { byte(self.0, 9) }
    pub fn rotation(&self) -> u8 { bits(self.0, 10, 4, 4) }
    pub fn hero_state(&self) -> u8 { bits(self.0, 10, 4, 0) }
    pub fn attack_speed(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn magic_speed(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 14)) }
    pub fn name(&self) -> String { texto(self.0, 16, 10) }
    pub fn appearance_and_effects(&self) -> &'a [u8] { parte(self.0, 26, usize::MAX) }
}


/// One or more character got into the observed scope of the player.
#[derive(Clone, Copy)]
pub struct AddCharactersToScope<'a>(&'a [u8]);

impl<'a> AddCharactersToScope<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x12, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn character_count(&self) -> u8 { byte(self.0, 4) }
    /// Elementos de tamano variable, sin interpretar.
    pub fn characters(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// One or more NPCs got into the observed scope of the player.
#[derive(Clone, Copy)]
pub struct AddNpcsToScope<'a>(&'a [u8]);

impl<'a> AddNpcsToScope<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x13, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn npc_count(&self) -> u8 { byte(self.0, 4) }
    pub fn np_cs(&self) -> impl Iterator<Item = AddNpcsToScopeNpcData<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<10>().0.iter().take(usize::from(self.npc_count())).map(|e| AddNpcsToScopeNpcData(e)) }
}

/// Un elemento de [`AddNpcsToScope`].
#[derive(Clone, Copy)]
pub struct AddNpcsToScopeNpcData<'a>(&'a [u8]);

impl<'a> AddNpcsToScopeNpcData<'a> {
    pub fn id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 0)) }
    pub fn type_number(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 2)) }
    pub fn current_position_x(&self) -> u8 { byte(self.0, 4) }
    pub fn current_position_y(&self) -> u8 { byte(self.0, 5) }
    pub fn target_position_x(&self) -> u8 { byte(self.0, 6) }
    pub fn target_position_y(&self) -> u8 { byte(self.0, 7) }
    pub fn rotation(&self) -> u8 { bits(self.0, 8, 4, 4) }
    pub fn effect_count(&self) -> u8 { byte(self.0, 9) }
}


/// One or more summoned monsters got into the observed scope of the player.
#[derive(Clone, Copy)]
pub struct AddSummonedMonstersToScope<'a>(&'a [u8]);

impl<'a> AddSummonedMonstersToScope<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x1F, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn monster_count(&self) -> u8 { byte(self.0, 4) }
    /// Elementos de tamano variable, sin interpretar.
    pub fn summoned_monsters(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// One or more objects (player, npc, etc.) on the map got out of scope, e.g. when the own player moved away from it/them or the object itself moved.
#[derive(Clone, Copy)]
pub struct MapObjectOutOfScope<'a>(&'a [u8]);

impl<'a> MapObjectOutOfScope<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x14, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn object_count(&self) -> u8 { byte(self.0, 3) }
    pub fn objects(&self) -> impl Iterator<Item = MapObjectOutOfScopeObjectId<'a>> + use<'a> { parte(self.0, 4, usize::MAX).as_chunks::<2>().0.iter().take(usize::from(self.object_count())).map(|e| MapObjectOutOfScopeObjectId(e)) }
}

/// Un elemento de [`MapObjectOutOfScope`].
#[derive(Clone, Copy)]
pub struct MapObjectOutOfScopeObjectId<'a>(&'a [u8]);

impl<'a> MapObjectOutOfScopeObjectId<'a> {
    pub fn id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 0)) }
}


/// An observed object was killed.
#[derive(Clone, Copy)]
pub struct ObjectGotKilled<'a>(&'a [u8]);

impl<'a> ObjectGotKilled<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x17, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn killed_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn skill_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn killer_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// An object performs an animation.
#[derive(Clone, Copy)]
pub struct ObjectAnimation<'a>(&'a [u8]);

impl<'a> ObjectAnimation<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x18, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn direction(&self) -> u8 { byte(self.0, 5) }
    pub fn animation(&self) -> u8 { byte(self.0, 6) }
    pub fn target_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// An object performs a skill which has effect on an area.
#[derive(Clone, Copy)]
pub struct AreaSkillAnimation<'a>(&'a [u8]);

impl<'a> AreaSkillAnimation<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x1E, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn point_x(&self) -> u8 { byte(self.0, 7) }
    pub fn point_y(&self) -> u8 { byte(self.0, 8) }
    pub fn rotation(&self) -> u8 { byte(self.0, 9) }
}


/// An object performs a skill which is directly targeted to another object.
#[derive(Clone, Copy)]
pub struct SkillAnimation<'a>(&'a [u8]);

impl<'a> SkillAnimation<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x19, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn target_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// A player cancelled a specific magic effect of a skill (Infinity Arrow, Wizardry Enhance), or an effect was removed due a timeout (Ice, Poison) or antidote.
#[derive(Clone, Copy)]
pub struct MagicEffectCancelled<'a>(&'a [u8]);

impl<'a> MagicEffectCancelled<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x1B, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn target_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
}


/// A player (rage fighter) performs the dark side skill on a target and sent a RageAttackRangeRequest.
#[derive(Clone, Copy)]
pub struct RageAttack<'a>(&'a [u8]);

impl<'a> RageAttack<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x4A, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn source_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn target_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// A player (rage fighter) performs the dark side skill on a target and sent a RageAttackRangeRequest.
#[derive(Clone, Copy)]
pub struct RageAttackRangeResponse<'a>(&'a [u8]);

impl<'a> RageAttackRangeResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x4B, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn targets(&self) -> impl Iterator<Item = RageAttackRangeResponseRageTarget<'a>> + use<'a> { parte(self.0, 6, usize::MAX).as_chunks::<2>().0.iter().take(usize::MAX).map(|e| RageAttackRangeResponseRageTarget(e)) }
}

/// Un elemento de [`RageAttackRangeResponse`].
#[derive(Clone, Copy)]
pub struct RageAttackRangeResponseRageTarget<'a>(&'a [u8]);

impl<'a> RageAttackRangeResponseRageTarget<'a> {
    pub fn target_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
}


/// The appearance of a player changed, all surrounding players are informed about it.
#[derive(Clone, Copy)]
pub struct AppearanceChanged<'a>(&'a [u8]);

impl<'a> AppearanceChanged<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x25, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn changed_player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// The appearance of a player changed, all surrounding players are informed about it.
#[derive(Clone, Copy)]
pub struct AppearanceChangedExtended<'a>(&'a [u8]);

impl<'a> AppearanceChangedExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x25, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn changed_player_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn item_slot(&self) -> u8 { byte(self.0, 6) }
    pub fn item_group(&self) -> u8 { byte(self.0, 7) }
    pub fn item_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn item_level(&self) -> u8 { byte(self.0, 10) }
    pub fn excellent_flags(&self) -> u8 { byte(self.0, 11) }
    pub fn ancient_discriminator(&self) -> u8 { byte(self.0, 12) }
    pub fn is_ancient_set_complete(&self) -> bool { bits(self.0, 13, 1, 0) == 1 }
}


/// The server wants to show a message above any kind of character, even NPCs.
#[derive(Clone, Copy)]
pub struct ObjectMessage<'a>(&'a [u8]);

impl<'a> ObjectMessage<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x01, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn message(&self) -> String { texto(self.0, 5, usize::MAX) }
}


/// Another player requests party from the receiver of this message.
#[derive(Clone, Copy)]
pub struct PartyRequest<'a>(&'a [u8]);

impl<'a> PartyRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x40, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn requester_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
}


/// A player joined a party or requested the current party list by opening the party dialog.
#[derive(Clone, Copy)]
pub struct PartyList<'a>(&'a [u8]);

impl<'a> PartyList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x42, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u8 { byte(self.0, 4) }
    pub fn members(&self) -> impl Iterator<Item = PartyListPartyMember<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<24>().0.iter().take(usize::from(self.count())).map(|e| PartyListPartyMember(e)) }
}

/// Un elemento de [`PartyList`].
#[derive(Clone, Copy)]
pub struct PartyListPartyMember<'a>(&'a [u8]);

impl<'a> PartyListPartyMember<'a> {
    pub fn name(&self) -> String { texto(self.0, 0, 10) }
    pub fn index(&self) -> u8 { byte(self.0, 10) }
    pub fn map_id(&self) -> u8 { byte(self.0, 11) }
    pub fn position_x(&self) -> u8 { byte(self.0, 12) }
    pub fn position_y(&self) -> u8 { byte(self.0, 13) }
    pub fn current_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn maximum_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
}


/// A party member got removed from a party in which the player is in.
#[derive(Clone, Copy)]
pub struct RemovePartyMember<'a>(&'a [u8]);

impl<'a> RemovePartyMember<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x43, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn index(&self) -> u8 { byte(self.0, 3) }
}


/// Periodically, when the health state of the party changed.
#[derive(Clone, Copy)]
pub struct PartyHealthUpdate<'a>(&'a [u8]);

impl<'a> PartyHealthUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x44, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u8 { byte(self.0, 3) }
    pub fn members(&self) -> impl Iterator<Item = PartyHealthUpdatePartyMemberHealth<'a>> + use<'a> { parte(self.0, 4, usize::MAX).as_chunks::<1>().0.iter().take(usize::from(self.count())).map(|e| PartyHealthUpdatePartyMemberHealth(e)) }
}

/// Un elemento de [`PartyHealthUpdate`].
#[derive(Clone, Copy)]
pub struct PartyHealthUpdatePartyMemberHealth<'a>(&'a [u8]);

impl<'a> PartyHealthUpdatePartyMemberHealth<'a> {
    pub fn index(&self) -> u8 { bits(self.0, 0, 4, 4) }
    pub fn value(&self) -> u8 { bits(self.0, 0, 4, 0) }
}


/// After the player requested to open his shop and this request was successful.
#[derive(Clone, Copy)]
pub struct PlayerShopOpenSuccessful<'a>(&'a [u8]);

impl<'a> PlayerShopOpenSuccessful<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x2));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
}


/// After the trading partner checked or unchecked the trade accept button.
#[derive(Clone, Copy)]
pub struct TradeButtonStateChanged<'a>(&'a [u8]);

impl<'a> TradeButtonStateChanged<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3C, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 3) }
}


pub mod trade_button_state {
    pub const UNCHECKED: u8 = 0;
    pub const CHECKED: u8 = 1;
    pub const RED: u8 = 2;
}

/// The trade money has been set by a previous request of the player.
#[derive(Clone, Copy)]
pub struct TradeMoneySetResponse<'a>(&'a [u8]);

impl<'a> TradeMoneySetResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3A, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// This message is sent when the trading partner put a certain amount of money (also 0) into the trade.
#[derive(Clone, Copy)]
pub struct TradeMoneyUpdate<'a>(&'a [u8]);

impl<'a> TradeMoneyUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3B, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn money_amount(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// The player which receives this message, sent a trade request to another player. This message is sent when the other player responded to this request.
#[derive(Clone, Copy)]
pub struct TradeRequestAnswer<'a>(&'a [u8]);

impl<'a> TradeRequestAnswer<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x37, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 20 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn accepted(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn name(&self) -> String { texto(self.0, 4, 10) }
    pub fn trade_partner_level(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 14)) }
    pub fn guild_id(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
}


/// A trade was requested by another player.
#[derive(Clone, Copy)]
pub struct TradeRequest<'a>(&'a [u8]);

impl<'a> TradeRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x36, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn name(&self) -> String { texto(self.0, 3, 10) }
}


/// A trade was finished.
#[derive(Clone, Copy)]
pub struct TradeFinished<'a>(&'a [u8]);

impl<'a> TradeFinished<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3D, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


pub mod trade_result {
    pub const CANCELLED: u8 = 0;
    pub const SUCCESS: u8 = 1;
    pub const FAILED_BY_FULL_INVENTORY: u8 = 2;
    pub const TIMED_OUT: u8 = 3;
    pub const FAILED_BY_ITEMS_NOT_ALLOWED_TO_TRADE: u8 = 4;
}

/// The trading partner added an item to the trade.
#[derive(Clone, Copy)]
pub struct TradeItemAdded<'a>(&'a [u8]);

impl<'a> TradeItemAdded<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x39, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn to_slot(&self) -> u8 { byte(self.0, 3) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 4, usize::MAX) }
}


/// The trading partner removed an item from the trade.
#[derive(Clone, Copy)]
pub struct TradeItemRemoved<'a>(&'a [u8]);

impl<'a> TradeItemRemoved<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x38, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn slot(&self) -> u8 { byte(self.0, 3) }
}


/// After the login request has been processed by the server.
#[derive(Clone, Copy)]
pub struct LoginResponse<'a>(&'a [u8]);

impl<'a> LoginResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF1, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> u8 { byte(self.0, 4) }
}


pub mod login_result {
    pub const INVALID_PASSWORD: u8 = 0;
    pub const OKAY: u8 = 1;
    pub const ACCOUNT_INVALID: u8 = 2;
    pub const ACCOUNT_ALREADY_CONNECTED: u8 = 3;
    pub const SERVER_IS_FULL: u8 = 4;
    pub const ACCOUNT_BLOCKED: u8 = 5;
    pub const WRONG_VERSION: u8 = 6;
    pub const CONNECTION_ERROR: u8 = 7;
    pub const CONNECTION_CLOSED3_FAILS: u8 = 8;
    pub const NO_CHARGE_INFO: u8 = 9;
    pub const SUBSCRIPTION_TERM_OVER: u8 = 10;
    pub const SUBSCRIPTION_TIME_OVER: u8 = 11;
    pub const TEMPORARY_BLOCKED: u8 = 14;
    pub const ONLY_PLAYERS_OVER15_YRS: u8 = 17;
    pub const BAD_COUNTRY: u8 = 210;
}

/// After the logout request has been processed by the server.
#[derive(Clone, Copy)]
pub struct LogoutResponse<'a>(&'a [u8]);

impl<'a> LogoutResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF1, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 4) }
}


/// A player sends a chat message.
#[derive(Clone, Copy)]
pub struct ChatMessage<'a>(&'a [u8]);

impl<'a> ChatMessage<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x00, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 2) }
    pub fn sender(&self) -> String { texto(self.0, 3, 10) }
    pub fn message(&self) -> String { texto(self.0, 13, usize::MAX) }
}


pub mod chat_message_type {
    pub const NORMAL: u8 = 0;
    pub const WHISPER: u8 = 2;
}

/// An object got hit in two cases: 1. When the own player is hit; 2. When the own player attacked some other object which got hit.
#[derive(Clone, Copy)]
pub struct ObjectHit<'a>(&'a [u8]);

impl<'a> ObjectHit<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x11, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn header_code(&self) -> u8 { byte(self.0, 2) }
    pub fn object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn health_damage(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn kind(&self) -> u8 { bits(self.0, 7, 4, 0) }
    pub fn is_rage_fighter_streak_hit(&self) -> bool { bits(self.0, 7, 1, 4) == 1 }
    pub fn is_rage_fighter_streak_final_hit(&self) -> bool { bits(self.0, 7, 1, 5) == 1 }
    pub fn is_double_damage(&self) -> bool { bits(self.0, 7, 1, 6) == 1 }
    pub fn is_triple_damage(&self) -> bool { bits(self.0, 7, 1, 7) == 1 }
    pub fn shield_damage(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 8)) }
}


/// An object got hit in two cases: 1. When the own player is hit; 2. When the own player attacked some other object which got hit.
#[derive(Clone, Copy)]
pub struct ObjectHitExtended<'a>(&'a [u8]);

impl<'a> ObjectHitExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x11, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 16 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn kind(&self) -> u8 { bits(self.0, 3, 4, 0) }
    pub fn is_rage_fighter_streak_hit(&self) -> bool { bits(self.0, 3, 1, 4) == 1 }
    pub fn is_rage_fighter_streak_final_hit(&self) -> bool { bits(self.0, 3, 1, 5) == 1 }
    pub fn is_double_damage(&self) -> bool { bits(self.0, 3, 1, 6) == 1 }
    pub fn is_triple_damage(&self) -> bool { bits(self.0, 3, 1, 7) == 1 }
    pub fn object_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn health_status(&self) -> u8 { byte(self.0, 6) }
    pub fn shield_status(&self) -> u8 { byte(self.0, 7) }
    pub fn health_damage(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn shield_damage(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
}


/// An object in the observed scope (including the own player) moved instantly.
#[derive(Clone, Copy)]
pub struct ObjectMoved<'a>(&'a [u8]);

impl<'a> ObjectMoved<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x15, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn header_code(&self) -> u8 { byte(self.0, 2) }
    pub fn object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 5) }
    pub fn position_y(&self) -> u8 { byte(self.0, 6) }
}


/// An object in the observed scope (including the own player) walked to another position.
#[derive(Clone, Copy)]
pub struct ObjectWalked<'a>(&'a [u8]);

impl<'a> ObjectWalked<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD4, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn header_code(&self) -> u8 { byte(self.0, 2) }
    pub fn object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn target_x(&self) -> u8 { byte(self.0, 5) }
    pub fn target_y(&self) -> u8 { byte(self.0, 6) }
    pub fn target_rotation(&self) -> u8 { bits(self.0, 7, 4, 4) }
    pub fn step_count(&self) -> u8 { bits(self.0, 7, 4, 0) }
    pub fn step_data(&self) -> &'a [u8] { parte(self.0, 8, usize::MAX) }
}


/// An object in the observed scope (including the own player) walked to another position.
#[derive(Clone, Copy)]
pub struct ObjectWalkedExtended<'a>(&'a [u8]);

impl<'a> ObjectWalkedExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD4, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn header_code(&self) -> u8 { byte(self.0, 2) }
    pub fn object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn source_x(&self) -> u8 { byte(self.0, 5) }
    pub fn source_y(&self) -> u8 { byte(self.0, 6) }
    pub fn target_x(&self) -> u8 { byte(self.0, 7) }
    pub fn target_y(&self) -> u8 { byte(self.0, 8) }
    pub fn target_rotation(&self) -> u8 { bits(self.0, 9, 4, 4) }
    pub fn step_count(&self) -> u8 { bits(self.0, 9, 4, 0) }
    pub fn step_data(&self) -> &'a [u8] { parte(self.0, 10, usize::MAX) }
}


/// A player gained experience.
#[derive(Clone, Copy)]
pub struct ExperienceGained<'a>(&'a [u8]);

impl<'a> ExperienceGained<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x16, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn killed_object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn added_experience(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn damage_of_last_hit(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// A player gained experience.
#[derive(Clone, Copy)]
pub struct ExperienceGainedExtended<'a>(&'a [u8]);

impl<'a> ExperienceGainedExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x16, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 16 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 3) }
    pub fn added_experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn damage_of_last_hit(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn killed_object_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn killer_object_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 14)) }
}


pub mod add_result {
    pub const UNDEFINED: u8 = 0;
    pub const NORMAL: u8 = 1;
    pub const MASTER: u8 = 2;
    pub const MAX_LEVEL_REACHED: u8 = 16;
    pub const MAX_MASTER_LEVEL_REACHED: u8 = 32;
    pub const MONSTER_LEVEL_TOO_LOW_FOR_MASTER_EXPERIENCE: u8 = 33;
}

/// The map was changed on the server side.
#[derive(Clone, Copy)]
pub struct MapChanged<'a>(&'a [u8]);

impl<'a> MapChanged<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x1C, Some(0x0F));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_map_change(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn map_number(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 7) }
    pub fn position_y(&self) -> u8 { byte(self.0, 8) }
    pub fn rotation(&self) -> u8 { byte(self.0, 9) }
}


/// The map was changed on the server side.
#[derive(Clone, Copy)]
pub struct MapChangedExtended<'a>(&'a [u8]);

impl<'a> MapChangedExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x1C, Some(0x0F));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 16 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_map_change(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn map_number(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 7) }
    pub fn position_y(&self) -> u8 { byte(self.0, 8) }
    pub fn rotation(&self) -> u8 { byte(self.0, 9) }
    pub fn map_discriminator(&self) -> u8 { byte(self.0, 15) }
}


/// When entering the game world with a character.
#[derive(Clone, Copy)]
pub struct ApplyKeyConfiguration<'a>(&'a [u8]);

impl<'a> ApplyKeyConfiguration<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x30));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn configuration(&self) -> &'a [u8] { parte(self.0, 4, usize::MAX) }
}


/// The items dropped on the ground.
#[derive(Clone, Copy)]
pub struct ItemsDropped<'a>(&'a [u8]);

impl<'a> ItemsDropped<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x20, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn item_count(&self) -> u8 { byte(self.0, 4) }
    /// Elementos de tamano variable, sin interpretar.
    pub fn items(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// Money dropped on the ground.
#[derive(Clone, Copy)]
pub struct MoneyDropped<'a>(&'a [u8]);

impl<'a> MoneyDropped<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x20, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn item_count(&self) -> u8 { byte(self.0, 4) }
    pub fn id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn is_fresh_drop(&self) -> bool { bits(self.0, 5, 1, 7) == 1 }
    pub fn position_x(&self) -> u8 { byte(self.0, 7) }
    pub fn position_y(&self) -> u8 { byte(self.0, 8) }
    pub fn money_number(&self) -> u8 { byte(self.0, 9) }
    pub fn amount(&self) -> u32 { u32::from_be_bytes([0, byte(self.0, 10), byte(self.0, 11), byte(self.0, 13)]) }
    pub fn money_group(&self) -> u8 { bits(self.0, 14, 8, 4) }
}


/// Money dropped on the ground.
#[derive(Clone, Copy)]
pub struct MoneyDroppedExtended<'a>(&'a [u8]);

impl<'a> MoneyDroppedExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x2F, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_fresh_drop(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 6) }
    pub fn position_y(&self) -> u8 { byte(self.0, 7) }
    pub fn amount(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// A dropped item was removed from the ground of the map, e.g. when it timed out or was picked up.
#[derive(Clone, Copy)]
pub struct ItemDropRemoved<'a>(&'a [u8]);

impl<'a> ItemDropRemoved<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x21, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn item_count(&self) -> u8 { byte(self.0, 4) }
    pub fn item_data(&self) -> impl Iterator<Item = ItemDropRemovedDroppedItemId<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<2>().0.iter().take(usize::from(self.item_count())).map(|e| ItemDropRemovedDroppedItemId(e)) }
}

/// Un elemento de [`ItemDropRemoved`].
#[derive(Clone, Copy)]
pub struct ItemDropRemovedDroppedItemId<'a>(&'a [u8]);

impl<'a> ItemDropRemovedDroppedItemId<'a> {
    pub fn id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 0)) }
}


/// A new item was added to the inventory.
#[derive(Clone, Copy)]
pub struct ItemAddedToInventory<'a>(&'a [u8]);

impl<'a> ItemAddedToInventory<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x22, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 3) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 4, usize::MAX) }
}


/// The player requested to drop an item of his inventory. This message is the response about the success of the request.
#[derive(Clone, Copy)]
pub struct ItemDropResponse<'a>(&'a [u8]);

impl<'a> ItemDropResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x23, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 4) }
}


/// The player requested to pick up an item from to ground to add it to his inventory, but it failed.
#[derive(Clone, Copy)]
pub struct ItemPickUpRequestFailed<'a>(&'a [u8]);

impl<'a> ItemPickUpRequestFailed<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x22, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn fail_reason(&self) -> u8 { byte(self.0, 3) }
}


pub mod item_pick_up_fail_reason {
    pub const ITEM_STACKED: u8 = 253;
    pub const __MAXIMUM_INVENTORY_MONEY_REACHED: u8 = 254;
    pub const GENERAL: u8 = 255;
}

/// The players money amount of the inventory has been changed and needs an update.
#[derive(Clone, Copy)]
pub struct InventoryMoneyUpdate<'a>(&'a [u8]);

impl<'a> InventoryMoneyUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x22, Some(0xFE));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn money(&self) -> u32 { u32::from_be_bytes(trozo(self.0, 4)) }
}


/// An item in the inventory or vault of the player has been moved.
#[derive(Clone, Copy)]
pub struct ItemMoved<'a>(&'a [u8]);

impl<'a> ItemMoved<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x24, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn target_storage_type(&self) -> u8 { byte(self.0, 3) }
    pub fn target_slot(&self) -> u8 { byte(self.0, 4) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// An item in the inventory or vault of the player could not be moved as requested by the player.
#[derive(Clone, Copy)]
pub struct ItemMoveRequestFailed<'a>(&'a [u8]);

impl<'a> ItemMoveRequestFailed<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x24, Some(0xFF));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// Periodically, or if the current health or shield changed on the server side, e.g. by hits.
#[derive(Clone, Copy)]
pub struct CurrentHealthAndShield<'a>(&'a [u8]);

impl<'a> CurrentHealthAndShield<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x26, Some(0xFF));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn health(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn shield(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// When the maximum health changed, e.g. by adding stat points or changed items.
#[derive(Clone, Copy)]
pub struct MaximumHealthAndShield<'a>(&'a [u8]);

impl<'a> MaximumHealthAndShield<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x26, Some(0xFE));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn health(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn shield(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// Periodically, or if the current stats, like health, shield, mana or attack speed changed on the server side, e.g. by hits.
#[derive(Clone, Copy)]
pub struct CurrentStatsExtended<'a>(&'a [u8]);

impl<'a> CurrentStatsExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x26, Some(0xFF));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn attack_speed(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 20)) }
    pub fn magic_speed(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 22)) }
}


/// When the maximum stats, like health, shield, mana or attack speed changed on the server side, e.g. by adding stat points or changed items.
#[derive(Clone, Copy)]
pub struct MaximumStatsExtended<'a>(&'a [u8]);

impl<'a> MaximumStatsExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x26, Some(0xFE));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 20 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
}


/// When the consumption of an item failed.
#[derive(Clone, Copy)]
pub struct ItemConsumptionFailed<'a>(&'a [u8]);

impl<'a> ItemConsumptionFailed<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x26, Some(0xFD));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn health(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn shield(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// When the consumption of an item failed.
#[derive(Clone, Copy)]
pub struct ItemConsumptionFailedExtended<'a>(&'a [u8]);

impl<'a> ItemConsumptionFailedExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x26, Some(0xFD));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// Setting the base stats of a character, e.g. set stats command or after a reset. Also right after the character information (F3 03), when a base stat is above 65535, which doesn't fit into its 16-bit field there.
#[derive(Clone, Copy)]
pub struct BaseStatsExtended<'a>(&'a [u8]);

impl<'a> BaseStatsExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x32));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn strength(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn agility(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn vitality(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn energy(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn command(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
}


/// The currently available mana or ability has changed, e.g. by using a skill.
#[derive(Clone, Copy)]
pub struct CurrentManaAndAbility<'a>(&'a [u8]);

impl<'a> CurrentManaAndAbility<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x27, Some(0xFF));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn mana(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn ability(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
}


/// The maximum available mana or ability has changed, e.g. by adding stat points.
#[derive(Clone, Copy)]
pub struct MaximumManaAndAbility<'a>(&'a [u8]);

impl<'a> MaximumManaAndAbility<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x27, Some(0xFE));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn mana(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn ability(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
}


/// The item has been removed from the inventory of the player.
#[derive(Clone, Copy)]
pub struct ItemRemoved<'a>(&'a [u8]);

impl<'a> ItemRemoved<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x28, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 3) }
    pub fn true_flag(&self) -> u8 { byte(self.0, 4) }
}


/// The client requested to consume a special item, e.g. a bottle of Ale.
#[derive(Clone, Copy)]
pub struct ConsumeItemWithEffect<'a>(&'a [u8]);

impl<'a> ConsumeItemWithEffect<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x29, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn item_type(&self) -> u8 { byte(self.0, 3) }
    pub fn effect_time_in_seconds(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
}


pub mod consumed_item_type {
    pub const ALE: u8 = 0;
    pub const REDEMY_OF_LOVE: u8 = 1;
    pub const POTION_OF_SOUL: u8 = 77;
}

/// The durability of an item in the inventory of the player has been changed.
#[derive(Clone, Copy)]
pub struct ItemDurabilityChanged<'a>(&'a [u8]);

impl<'a> ItemDurabilityChanged<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x2A, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 3) }
    pub fn durability(&self) -> u8 { byte(self.0, 4) }
    pub fn by_consumption(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
}


/// The player requested to consume a fruit.
#[derive(Clone, Copy)]
pub struct FruitConsumptionResponse<'a>(&'a [u8]);

impl<'a> FruitConsumptionResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x2C, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
    pub fn stat_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn stat_type(&self) -> u8 { byte(self.0, 6) }
}


pub mod fruit_consumption_result {
    pub const PLUS_SUCCESS: u8 = 0;
    pub const PLUS_FAILED: u8 = 1;
    pub const PLUS_PREVENTED: u8 = 2;
    pub const MINUS_SUCCESS: u8 = 3;
    pub const MINUS_FAILED: u8 = 4;
    pub const MINUS_PREVENTED: u8 = 5;
    pub const MINUS_SUCCESS_CASH_SHOP_FRUIT: u8 = 6;
    pub const PREVENTED_BY_EQUIPPED_ITEMS: u8 = 16;
    pub const PLUS_PREVENTED_BY_MAXIMUM: u8 = 33;
    pub const MINUS_PREVENTED_BY_MAXIMUM: u8 = 37;
    pub const MINUS_PREVENTED_BY_DEFAULT: u8 = 38;
}

pub mod fruit_stat_type {
    pub const ENERGY: u8 = 0;
    pub const VITALITY: u8 = 1;
    pub const AGILITY: u8 = 2;
    pub const STRENGTH: u8 = 3;
    pub const LEADERSHIP: u8 = 4;
}

/// The player requested to consume an item which gives a magic effect.
#[derive(Clone, Copy)]
pub struct EffectItemConsumption<'a>(&'a [u8]);

impl<'a> EffectItemConsumption<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x2D, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 17 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn origin(&self) -> u8 { byte(self.0, 4) }
    pub fn type_(&self) -> u8 { byte(self.0, 6) }
    pub fn action(&self) -> u8 { byte(self.0, 8) }
    pub fn remaining_seconds(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn magic_effect_number(&self) -> u8 { byte(self.0, 16) }
}


pub mod effect_origin {
    pub const UNDEFINED: u8 = 0;
    pub const HALLOWEEN_AND_CHERRY_BLOSSOM_EVENT: u8 = 1;
    pub const CASH_SHOP_ITEM: u8 = 2;
}

pub mod effect_action {
    pub const ADD: u8 = 0;
    pub const REMOVE: u8 = 1;
    pub const REPLACE: u8 = 2;
}

pub mod effect_type {
    pub const ATTACK_SPEED: u8 = 1;
    pub const DAMAGE: u8 = 2;
    pub const DEFENSE: u8 = 3;
    pub const MAXIMUM_HEALTH: u8 = 4;
    pub const MAXIMUM_MANA: u8 = 5;
    pub const EXPERIENCE_RATE: u8 = 6;
    pub const DROP_RATE: u8 = 7;
    pub const SUSTENANCE: u8 = 8;
    pub const STRENGTH: u8 = 9;
    pub const AGILITY: u8 = 10;
    pub const VITALITY: u8 = 11;
    pub const ENERGY: u8 = 12;
    pub const LEADERSHIP: u8 = 13;
    pub const PHYSICAL_DAMAGE: u8 = 14;
    pub const WIZARDRY_DAMAGE: u8 = 15;
    pub const MOBILITY: u8 = 16;
}

/// After the client talked to an NPC which should cause a dialog to open on the client side.
#[derive(Clone, Copy)]
pub struct NpcWindowResponse<'a>(&'a [u8]);

impl<'a> NpcWindowResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x30, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn window(&self) -> u8 { byte(self.0, 3) }
}


pub mod npc_window {
    pub const MERCHANT: u8 = 0;
    pub const MERCHANT1: u8 = 1;
    pub const VAULT_STORAGE: u8 = 2;
    pub const CHAOS_MACHINE: u8 = 3;
    pub const DEVIL_SQUARE: u8 = 4;
    pub const BLOOD_CASTLE: u8 = 6;
    pub const PET_TRAINER: u8 = 7;
    pub const LAHAP: u8 = 9;
    pub const CASTLE_SENIOR_NPC: u8 = 12;
    pub const CASTLE_SIEGE_GUARDSMAN: u8 = 13;
    pub const ELPHIS_REFINERY: u8 = 17;
    pub const REFINE_STONE_MAKING: u8 = 18;
    pub const REMOVE_JOH_OPTION: u8 = 19;
    pub const ILLUSION_TEMPLE: u8 = 20;
    pub const CHAOS_CARD_COMBINATION: u8 = 21;
    pub const CHERRY_BLOSSOM_BRANCHES_ASSEMBLY: u8 = 22;
    pub const SEED_MASTER: u8 = 23;
    pub const SEED_RESEARCHER: u8 = 24;
    pub const STAT_RE_INITIALIZER: u8 = 25;
    pub const DELGADO_LUCKY_COIN_REGISTRATION: u8 = 32;
    pub const DOORKEEPER_TITUS_DUEL_WATCH: u8 = 33;
    pub const MOSS_MERCHANT: u8 = 34;
    pub const LUGARD_DOPPELGANGER_ENTRY: u8 = 35;
    pub const JERINT_GAION_EVENTENTRY: u8 = 36;
    pub const JULIA_WARP_MARKET_SERVER: u8 = 37;
    pub const COMBINE_LUCKY_ITEM: u8 = 38;
}

/// The player opens a merchant npc or the vault. It's sent after the dialog was opened by another message.
#[derive(Clone, Copy)]
pub struct StoreItemList<'a>(&'a [u8]);

impl<'a> StoreItemList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x31, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 4) }
    pub fn item_count(&self) -> u8 { byte(self.0, 5) }
    /// Elementos de tamano variable, sin interpretar.
    pub fn items(&self) -> &'a [u8] { parte(self.0, 6, usize::MAX) }
}


pub mod item_window {
    pub const NORMAL: u8 = 0;
    pub const CHAOS_MACHINE: u8 = 3;
    pub const RESURRECTION_FAILED: u8 = 5;
}

/// The request of buying an item from a NPC failed.
#[derive(Clone, Copy)]
pub struct NpcItemBuyFailed<'a>(&'a [u8]);

impl<'a> NpcItemBuyFailed<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x32, Some(0xFF));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// The request of buying an item from a player or npc was successful.
#[derive(Clone, Copy)]
pub struct ItemBought<'a>(&'a [u8]);

impl<'a> ItemBought<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x32, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 3) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 4, usize::MAX) }
}


/// The result of a previous item sell request.
#[derive(Clone, Copy)]
pub struct NpcItemSellResult<'a>(&'a [u8]);

impl<'a> NpcItemSellResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x33, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// The player requested to set a price for an item of the players shop.
#[derive(Clone, Copy)]
pub struct PlayerShopSetItemPriceResponse<'a>(&'a [u8]);

impl<'a> PlayerShopSetItemPriceResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 5) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


pub mod item_price_set_result {
    pub const FAILED: u8 = 0;
    pub const SUCCESS: u8 = 1;
    pub const ITEM_SLOT_OUT_OF_RANGE: u8 = 2;
    pub const ITEM_NOT_FOUND: u8 = 3;
    pub const PRICE_NEGATIVE: u8 = 4;
    pub const ITEM_IS_BLOCKED: u8 = 5;
    pub const CHARACTER_LEVEL_TOO_LOW: u8 = 6;
}

/// After a player in scope requested to close his shop or after all items has been sold.
#[derive(Clone, Copy)]
pub struct PlayerShopClosed<'a>(&'a [u8]);

impl<'a> PlayerShopClosed<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x3));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
}


/// An item of the players shop was sold to another player.
#[derive(Clone, Copy)]
pub struct PlayerShopItemSoldToPlayer<'a>(&'a [u8]);

impl<'a> PlayerShopItemSoldToPlayer<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x08));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 4) }
    pub fn buyer_name(&self) -> String { texto(self.0, 5, 10) }
}


/// After the player requested to close his shop or after all items has been sold.
#[derive(Clone, Copy)]
pub struct ClosePlayerShopDialog<'a>(&'a [u8]);

impl<'a> ClosePlayerShopDialog<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x12));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
}


/// After the player requested to open a shop of another player.
#[derive(Clone, Copy)]
pub struct PlayerShopItemList<'a>(&'a [u8]);

impl<'a> PlayerShopItemList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 55 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn action(&self) -> u8 { byte(self.0, 4) }
    pub fn success(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
    pub fn player_name(&self) -> String { texto(self.0, 8, 10) }
    pub fn shop_name(&self) -> String { texto(self.0, 18, 36) }
    pub fn item_count(&self) -> u8 { byte(self.0, 54) }
    pub fn items(&self) -> impl Iterator<Item = PlayerShopItem<'a>> + use<'a> { parte(self.0, 55, usize::MAX).as_chunks::<20>().0.iter().take(usize::from(self.item_count())).map(|e| PlayerShopItem(e)) }
}


pub mod action_kind {
    pub const BY_REQUEST: u8 = 5;
    pub const UPDATE_AFTER_ITEM_CHANGE: u8 = 19;
}

/// After the player requested to buy an item of a shop of another player.
#[derive(Clone, Copy)]
pub struct PlayerShopBuyResult<'a>(&'a [u8]);

impl<'a> PlayerShopBuyResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 21 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn seller_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 7, 13) }
    pub fn item_slot(&self) -> u8 { byte(self.0, 20) }
}


pub mod result_kind {
    pub const UNDEFINED: u8 = 0;
    pub const SUCCESS: u8 = 1;
    pub const NOT_AVAILABLE: u8 = 2;
    pub const SHOP_NOT_OPENED: u8 = 3;
    pub const IN_TRANSACTION: u8 = 4;
    pub const INVALID_SHOP_SLOT: u8 = 5;
    pub const NAME_MISMATCH_OR_PRICE_MISSING: u8 = 6;
    pub const LACK_OF_MONEY: u8 = 7;
    pub const MONEY_OVERFLOW_OR_NOT_ENOUGH_SPACE: u8 = 8;
    pub const ITEM_BLOCK: u8 = 9;
}

/// After the player requested to buy an item of a shop of another player.
#[derive(Clone, Copy)]
pub struct PlayerShopBuyResultExtended<'a>(&'a [u8]);

impl<'a> PlayerShopBuyResultExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn seller_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn result(&self) -> u8 { byte(self.0, 6) }
    pub fn item_slot(&self) -> u8 { byte(self.0, 7) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 8, usize::MAX) }
}


/// After the player requested to open a shop of another player.
#[derive(Clone, Copy)]
pub struct PlayerShopItemListExtended<'a>(&'a [u8]);

impl<'a> PlayerShopItemListExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 55 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn action(&self) -> u8 { byte(self.0, 4) }
    pub fn success(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
    pub fn player_name(&self) -> String { texto(self.0, 8, 10) }
    pub fn shop_name(&self) -> String { texto(self.0, 18, 36) }
    pub fn item_count(&self) -> u8 { byte(self.0, 54) }
    /// Elementos de tamano variable, sin interpretar.
    pub fn items(&self) -> &'a [u8] { parte(self.0, 55, usize::MAX) }
}


/// After entering the game world, and before the player shop of another player is shown, when the server allows prices in player shops which are not paid in zen.
#[derive(Clone, Copy)]
pub struct PlayerShopPriceTypesExtended<'a>(&'a [u8]);

impl<'a> PlayerShopPriceTypesExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x0A));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u8 { byte(self.0, 4) }
    pub fn price_types(&self) -> impl Iterator<Item = PlayerShopPriceTypesExtendedPlayerShopPriceType<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<2>().0.iter().take(usize::from(self.count())).map(|e| PlayerShopPriceTypesExtendedPlayerShopPriceType(e)) }
}

/// Un elemento de [`PlayerShopPriceTypesExtended`].
#[derive(Clone, Copy)]
pub struct PlayerShopPriceTypesExtendedPlayerShopPriceType<'a>(&'a [u8]);

impl<'a> PlayerShopPriceTypesExtendedPlayerShopPriceType<'a> {
    pub fn price_item_type(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
}


/// After the player gets into scope of a player with an opened shop.
#[derive(Clone, Copy)]
pub struct PlayerShops<'a>(&'a [u8]);

impl<'a> PlayerShops<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn shop_count(&self) -> u8 { byte(self.0, 5) }
    pub fn shops(&self) -> impl Iterator<Item = PlayerShopsPlayerShop<'a>> + use<'a> { parte(self.0, 6, usize::MAX).as_chunks::<38>().0.iter().take(usize::from(self.shop_count())).map(|e| PlayerShopsPlayerShop(e)) }
}

/// Un elemento de [`PlayerShops`].
#[derive(Clone, Copy)]
pub struct PlayerShopsPlayerShop<'a>(&'a [u8]);

impl<'a> PlayerShopsPlayerShop<'a> {
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 0)) }
    pub fn store_name(&self) -> String { texto(self.0, 2, 36) }
}


/// The player wears a monster transformation ring.
#[derive(Clone, Copy)]
pub struct AddTransformedCharactersToScope<'a>(&'a [u8]);

impl<'a> AddTransformedCharactersToScope<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x45, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn character_count(&self) -> u8 { byte(self.0, 4) }
    /// Elementos de tamano variable, sin interpretar.
    pub fn characters(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// The player wears a monster transformation ring (extended client).
#[derive(Clone, Copy)]
pub struct AddTransformedCharacterToScopeExtended<'a>(&'a [u8]);

impl<'a> AddTransformedCharacterToScopeExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x45, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn character_count(&self) -> u8 { byte(self.0, 4) }
    pub fn id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn current_position_x(&self) -> u8 { byte(self.0, 7) }
    pub fn current_position_y(&self) -> u8 { byte(self.0, 8) }
    pub fn skin(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 9)) }
    pub fn name(&self) -> String { texto(self.0, 11, 10) }
    pub fn target_position_x(&self) -> u8 { byte(self.0, 21) }
    pub fn target_position_y(&self) -> u8 { byte(self.0, 22) }
    pub fn rotation(&self) -> u8 { bits(self.0, 23, 4, 4) }
    pub fn hero_state(&self) -> u8 { bits(self.0, 23, 4, 0) }
    pub fn appearance_and_effects(&self) -> &'a [u8] { parte(self.0, 24, usize::MAX) }
}


/// The server wants to alter the terrain attributes of a map at runtime.
#[derive(Clone, Copy)]
pub struct ChangeTerrainAttributes<'a>(&'a [u8]);

impl<'a> ChangeTerrainAttributes<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x46, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn attribute(&self) -> u8 { byte(self.0, 4) }
    pub fn remove_attribute(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
    pub fn area_count(&self) -> u8 { byte(self.0, 6) }
    pub fn areas(&self) -> impl Iterator<Item = ChangeTerrainAttributesTerrainArea<'a>> + use<'a> { parte(self.0, 7, usize::MAX).as_chunks::<4>().0.iter().take(usize::from(self.area_count())).map(|e| ChangeTerrainAttributesTerrainArea(e)) }
}

/// Un elemento de [`ChangeTerrainAttributes`].
#[derive(Clone, Copy)]
pub struct ChangeTerrainAttributesTerrainArea<'a>(&'a [u8]);

impl<'a> ChangeTerrainAttributesTerrainArea<'a> {
    pub fn start_x(&self) -> u8 { byte(self.0, 0) }
    pub fn start_y(&self) -> u8 { byte(self.0, 1) }
    pub fn end_x(&self) -> u8 { byte(self.0, 2) }
    pub fn end_y(&self) -> u8 { byte(self.0, 3) }
}


pub mod terrain_attribute_type {
    pub const SAFEZONE: u8 = 1;
    pub const CHARACTER: u8 = 2;
    pub const BLOCKED: u8 = 4;
    pub const NO_GROUND: u8 = 8;
    pub const WATER: u8 = 16;
}

/// After a player achieved or lost something.
#[derive(Clone, Copy)]
pub struct ShowEffect<'a>(&'a [u8]);

impl<'a> ShowEffect<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x48, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn effect(&self) -> u8 { byte(self.0, 5) }
}


/// After the game client requested it, usually after a successful login.
#[derive(Clone, Copy)]
pub struct CharacterList<'a>(&'a [u8]);

impl<'a> CharacterList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn unlock_flags(&self) -> u8 { byte(self.0, 4) }
    pub fn move_cnt(&self) -> u8 { byte(self.0, 5) }
    pub fn character_count(&self) -> u8 { byte(self.0, 6) }
    pub fn is_vault_extended(&self) -> bool { bits(self.0, 7, 1, 0) == 1 }
    pub fn characters(&self) -> impl Iterator<Item = CharacterListCharacterData<'a>> + use<'a> { parte(self.0, 8, usize::MAX).as_chunks::<34>().0.iter().take(usize::from(self.character_count())).map(|e| CharacterListCharacterData(e)) }
}

/// Un elemento de [`CharacterList`].
#[derive(Clone, Copy)]
pub struct CharacterListCharacterData<'a>(&'a [u8]);

impl<'a> CharacterListCharacterData<'a> {
    pub fn slot_index(&self) -> u8 { byte(self.0, 0) }
    pub fn name(&self) -> String { texto(self.0, 1, 10) }
    pub fn level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn status(&self) -> u8 { bits(self.0, 14, 4, 0) }
    pub fn is_item_block_active(&self) -> bool { bits(self.0, 14, 1, 4) == 1 }
    pub fn appearance(&self) -> &'a [u8] { parte(self.0, 15, 18) }
    pub fn guild_position(&self) -> u8 { byte(self.0, 33) }
}


/// After the game client requested it, usually after a successful login.
#[derive(Clone, Copy)]
pub struct CharacterListExtended<'a>(&'a [u8]);

impl<'a> CharacterListExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn unlock_flags(&self) -> u8 { byte(self.0, 4) }
    pub fn move_cnt(&self) -> u8 { byte(self.0, 5) }
    pub fn character_count(&self) -> u8 { byte(self.0, 6) }
    pub fn is_vault_extended(&self) -> bool { bits(self.0, 7, 1, 0) == 1 }
    pub fn characters(&self) -> impl Iterator<Item = CharacterListExtendedCharacterData<'a>> + use<'a> { parte(self.0, 8, usize::MAX).as_chunks::<44>().0.iter().take(usize::from(self.character_count())).map(|e| CharacterListExtendedCharacterData(e)) }
}

/// Un elemento de [`CharacterListExtended`].
#[derive(Clone, Copy)]
pub struct CharacterListExtendedCharacterData<'a>(&'a [u8]);

impl<'a> CharacterListExtendedCharacterData<'a> {
    pub fn slot_index(&self) -> u8 { byte(self.0, 0) }
    pub fn name(&self) -> String { texto(self.0, 1, 10) }
    pub fn level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn status(&self) -> u8 { bits(self.0, 14, 4, 0) }
    pub fn is_item_block_active(&self) -> bool { bits(self.0, 14, 1, 4) == 1 }
    pub fn appearance(&self) -> &'a [u8] { parte(self.0, 15, 27) }
    pub fn guild_position(&self) -> u8 { byte(self.0, 42) }
}


/// It's send right after the CharacterList, in the character selection screen, if the account has any unlocked character classes.
#[derive(Clone, Copy)]
pub struct CharacterClassCreationUnlock<'a>(&'a [u8]);

impl<'a> CharacterClassCreationUnlock<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xDE, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn unlock_flags(&self) -> u8 { byte(self.0, 4) }
}


/// After the server successfully processed a character creation request.
#[derive(Clone, Copy)]
pub struct CharacterCreationSuccessful<'a>(&'a [u8]);

impl<'a> CharacterCreationSuccessful<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 20 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn character_name(&self) -> String { texto(self.0, 5, 10) }
    pub fn character_slot(&self) -> u8 { byte(self.0, 15) }
    pub fn level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 16)) }
    pub fn class(&self) -> u8 { bits(self.0, 18, 8, 3) }
    pub fn character_status(&self) -> u8 { byte(self.0, 19) }
    pub fn preview_data(&self) -> &'a [u8] { parte(self.0, 20, usize::MAX) }
}


/// After the server processed a character creation request without success.
#[derive(Clone, Copy)]
pub struct CharacterCreationFailed<'a>(&'a [u8]);

impl<'a> CharacterCreationFailed<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// The character respawned after death.
#[derive(Clone, Copy)]
pub struct RespawnAfterDeath<'a>(&'a [u8]);

impl<'a> RespawnAfterDeath<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 28 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 4) }
    pub fn position_y(&self) -> u8 { byte(self.0, 5) }
    pub fn map_number(&self) -> u8 { byte(self.0, 6) }
    pub fn direction(&self) -> u8 { byte(self.0, 7) }
    pub fn current_health(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn current_mana(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
    pub fn current_shield(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn current_ability(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 14)) }
    pub fn experience(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 16)) }
    pub fn money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 24)) }
}


/// The character respawned after death.
#[derive(Clone, Copy)]
pub struct RespawnAfterDeathExtended<'a>(&'a [u8]);

impl<'a> RespawnAfterDeathExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 36 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 4) }
    pub fn position_y(&self) -> u8 { byte(self.0, 5) }
    pub fn map_number(&self) -> u8 { byte(self.0, 6) }
    pub fn direction(&self) -> u8 { byte(self.0, 7) }
    pub fn current_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn current_mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn current_shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn current_ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
    pub fn experience(&self) -> u64 { u64::from_le_bytes(trozo(self.0, 24)) }
    pub fn money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 32)) }
}


/// The character got damaged by being poisoned on old client versions.
#[derive(Clone, Copy)]
pub struct PoisonDamage<'a>(&'a [u8]);

impl<'a> PoisonDamage<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn health_damage(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn current_shield(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
}


/// After a the hero state of an observed character changed.
#[derive(Clone, Copy)]
pub struct HeroStateChanged<'a>(&'a [u8]);

impl<'a> HeroStateChanged<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x08));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn new_state(&self) -> u8 { byte(self.0, 6) }
}


/// After a skill got added to the skill list, e.g. by equipping an item or learning a skill.
#[derive(Clone, Copy)]
pub struct SkillAdded<'a>(&'a [u8]);

impl<'a> SkillAdded<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x11));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn flag(&self) -> u8 { byte(self.0, 4) }
    pub fn list_type(&self) -> u8 { byte(self.0, 5) }
    pub fn skill_index(&self) -> u8 { byte(self.0, 6) }
    pub fn skill_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 7)) }
    pub fn skill_level(&self) -> u8 { byte(self.0, 9) }
}


/// After a skill got removed from the skill list, e.g. by removing an equipped item.
#[derive(Clone, Copy)]
pub struct SkillRemoved<'a>(&'a [u8]);

impl<'a> SkillRemoved<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x11));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn flag(&self) -> u8 { byte(self.0, 4) }
    pub fn list_type(&self) -> u8 { byte(self.0, 5) }
    pub fn skill_index(&self) -> u8 { byte(self.0, 6) }
    pub fn skill_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 7)) }
}


/// Usually, when the player entered the game with a character. When skills get added or removed, this message is sent as well, but with a misleading count.
#[derive(Clone, Copy)]
pub struct SkillListUpdate<'a>(&'a [u8]);

impl<'a> SkillListUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x11));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u8 { byte(self.0, 4) }
    pub fn list_type(&self) -> u8 { byte(self.0, 5) }
    pub fn skills(&self) -> impl Iterator<Item = SkillListUpdateSkillEntry<'a>> + use<'a> { parte(self.0, 6, usize::MAX).as_chunks::<4>().0.iter().take(usize::from(self.count())).map(|e| SkillListUpdateSkillEntry(e)) }
}

/// Un elemento de [`SkillListUpdate`].
#[derive(Clone, Copy)]
pub struct SkillListUpdateSkillEntry<'a>(&'a [u8]);

impl<'a> SkillListUpdateSkillEntry<'a> {
    pub fn skill_index(&self) -> u8 { byte(self.0, 0) }
    pub fn skill_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 1)) }
    pub fn skill_level(&self) -> u8 { byte(self.0, 3) }
}


/// After the client focused the character successfully on the server side.
#[derive(Clone, Copy)]
pub struct CharacterFocused<'a>(&'a [u8]);

impl<'a> CharacterFocused<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x15));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn character_name(&self) -> String { texto(self.0, 4, 10) }
}


/// After the server processed a character stat increase request packet.
#[derive(Clone, Copy)]
pub struct CharacterStatIncreaseResponse<'a>(&'a [u8]);

impl<'a> CharacterStatIncreaseResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 4, 1, 4) == 1 }
    pub fn attribute(&self) -> u8 { bits(self.0, 4, 4, 0) }
    pub fn updated_dependent_maximum_stat(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn updated_maximum_shield(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn updated_maximum_ability(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
}


/// After the server processed a character stat increase request packet.
#[derive(Clone, Copy)]
pub struct CharacterStatIncreaseResponseExtended<'a>(&'a [u8]);

impl<'a> CharacterStatIncreaseResponseExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn attribute(&self) -> u8 { byte(self.0, 4) }
    pub fn added_amount(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn updated_maximum_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn updated_maximum_mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn updated_maximum_shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn updated_maximum_ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
}


/// After the server processed a character delete response of the client.
#[derive(Clone, Copy)]
pub struct CharacterDeleteResponse<'a>(&'a [u8]);

impl<'a> CharacterDeleteResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


pub mod character_delete_result {
    pub const UNSUCCESSFUL: u8 = 0;
    pub const SUCCESSFUL: u8 = 1;
    pub const WRONG_SECURITY_CODE: u8 = 2;
}

/// After a character leveled up.
#[derive(Clone, Copy)]
pub struct CharacterLevelUpdate<'a>(&'a [u8]);

impl<'a> CharacterLevelUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn level_up_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn maximum_health(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn maximum_mana(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
    pub fn maximum_shield(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn maximum_ability(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 14)) }
    pub fn fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 16)) }
    pub fn maximum_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 18)) }
    pub fn negative_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 20)) }
    pub fn maximum_negative_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 22)) }
}


/// After the character was selected by the player and entered the game.
#[derive(Clone, Copy)]
pub struct CharacterInformation<'a>(&'a [u8]);

impl<'a> CharacterInformation<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 69 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn x(&self) -> u8 { byte(self.0, 4) }
    pub fn y(&self) -> u8 { byte(self.0, 5) }
    pub fn map_id(&self) -> u8 { byte(self.0, 6) }
    pub fn direction(&self) -> u8 { byte(self.0, 7) }
    pub fn current_experience(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 8)) }
    pub fn experience_for_next_level(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 16)) }
    pub fn level_up_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 24)) }
    pub fn strength(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 26)) }
    pub fn agility(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 28)) }
    pub fn vitality(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 30)) }
    pub fn energy(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 32)) }
    pub fn current_health(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 34)) }
    pub fn maximum_health(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 36)) }
    pub fn current_mana(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 38)) }
    pub fn maximum_mana(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 40)) }
    pub fn current_shield(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 42)) }
    pub fn maximum_shield(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 44)) }
    pub fn current_ability(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 46)) }
    pub fn maximum_ability(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 48)) }
    pub fn money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 52)) }
    pub fn hero_state(&self) -> u8 { byte(self.0, 56) }
    pub fn status(&self) -> u8 { byte(self.0, 57) }
    pub fn used_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 58)) }
    pub fn max_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 60)) }
    pub fn leadership(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 62)) }
    pub fn used_negative_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 64)) }
    pub fn max_negative_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 66)) }
    pub fn inventory_extensions(&self) -> u8 { byte(self.0, 68) }
}


/// After a character leveled up.
#[derive(Clone, Copy)]
pub struct CharacterLevelUpdateExtended<'a>(&'a [u8]);

impl<'a> CharacterLevelUpdateExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 32 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn level_up_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn maximum_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn maximum_mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn maximum_shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn maximum_ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
    pub fn fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 24)) }
    pub fn maximum_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 26)) }
    pub fn negative_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 28)) }
    pub fn maximum_negative_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 30)) }
}


/// After the character was selected by the player and entered the game.
#[derive(Clone, Copy)]
pub struct CharacterInformationExtended<'a>(&'a [u8]);

impl<'a> CharacterInformationExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 93 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn x(&self) -> u8 { byte(self.0, 4) }
    pub fn y(&self) -> u8 { byte(self.0, 5) }
    pub fn map_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn current_experience(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 8)) }
    pub fn experience_for_next_level(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 16)) }
    pub fn level_up_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 24)) }
    pub fn strength(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 26)) }
    pub fn agility(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 28)) }
    pub fn vitality(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 30)) }
    pub fn energy(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 32)) }
    pub fn leadership(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 34)) }
    pub fn current_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 36)) }
    pub fn maximum_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 40)) }
    pub fn current_mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 44)) }
    pub fn maximum_mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 48)) }
    pub fn current_shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 52)) }
    pub fn maximum_shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 56)) }
    pub fn current_ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 60)) }
    pub fn maximum_ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 64)) }
    pub fn money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 68)) }
    pub fn hero_state(&self) -> u8 { byte(self.0, 72) }
    pub fn status(&self) -> u8 { byte(self.0, 73) }
    pub fn used_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 74)) }
    pub fn max_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 76)) }
    pub fn used_negative_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 78)) }
    pub fn max_negative_fruit_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 80)) }
    pub fn attack_speed(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 82)) }
    pub fn magic_speed(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 84)) }
    pub fn maximum_attack_speed(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 86)) }
    pub fn inventory_extensions(&self) -> u8 { byte(self.0, 88) }
    pub fn resets(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 90)) }
    pub fn map_discriminator(&self) -> u8 { byte(self.0, 92) }
}


/// The player entered the game or finished a trade.
#[derive(Clone, Copy)]
pub struct CharacterInventory<'a>(&'a [u8]);

impl<'a> CharacterInventory<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x10));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn item_count(&self) -> u8 { byte(self.0, 5) }
    /// Elementos de tamano variable, sin interpretar.
    pub fn items(&self) -> &'a [u8] { parte(self.0, 6, usize::MAX) }
}


/// An item in the inventory got upgraded by the player, e.g. by applying a jewel.
#[derive(Clone, Copy)]
pub struct InventoryItemUpgraded<'a>(&'a [u8]);

impl<'a> InventoryItemUpgraded<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x14));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 4) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// When health of a summoned monster (Elf Skill) changed.
#[derive(Clone, Copy)]
pub struct SummonHealthUpdate<'a>(&'a [u8]);

impl<'a> SummonHealthUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x20));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn health_percent(&self) -> u8 { byte(self.0, 4) }
}


/// Every second during a guild soccer match.
#[derive(Clone, Copy)]
pub struct GuildSoccerTimeUpdate<'a>(&'a [u8]);

impl<'a> GuildSoccerTimeUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x22));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn seconds(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
}


/// Whenever the score of the soccer game changed, and at the beginning of the match.
#[derive(Clone, Copy)]
pub struct GuildSoccerScoreUpdate<'a>(&'a [u8]);

impl<'a> GuildSoccerScoreUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x23));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 22 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn red_team_name(&self) -> String { texto(self.0, 4, 8) }
    pub fn red_team_goals(&self) -> u8 { byte(self.0, 12) }
    pub fn blue_team_name(&self) -> String { texto(self.0, 13, 8) }
    pub fn blue_team_goals(&self) -> u8 { byte(self.0, 21) }
}


/// E.g. when event items are dropped to the floor, or a specific dialog should be shown.
#[derive(Clone, Copy)]
pub struct ServerCommand<'a>(&'a [u8]);

impl<'a> ServerCommand<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x40));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn command_type(&self) -> u8 { byte(self.0, 4) }
    pub fn parameter1(&self) -> u8 { byte(self.0, 5) }
    pub fn parameter2(&self) -> u8 { byte(self.0, 6) }
}


/// E.g. when event items are dropped to the floor.
#[derive(Clone, Copy)]
pub struct ShowFireworks<'a>(&'a [u8]);

impl<'a> ShowFireworks<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x40));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn effect_type(&self) -> u8 { byte(self.0, 4) }
    pub fn x(&self) -> u8 { byte(self.0, 5) }
    pub fn y(&self) -> u8 { byte(self.0, 6) }
}


/// E.g. when event items are dropped to the floor.
#[derive(Clone, Copy)]
pub struct ShowChristmasFireworks<'a>(&'a [u8]);

impl<'a> ShowChristmasFireworks<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x40));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn effect_type(&self) -> u8 { byte(self.0, 4) }
    pub fn x(&self) -> u8 { byte(self.0, 5) }
    pub fn y(&self) -> u8 { byte(self.0, 6) }
}


/// E.g. when event items are dropped to the floor.
#[derive(Clone, Copy)]
pub struct PlayFanfareSound<'a>(&'a [u8]);

impl<'a> PlayFanfareSound<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x40));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn effect_type(&self) -> u8 { byte(self.0, 4) }
    pub fn x(&self) -> u8 { byte(self.0, 5) }
    pub fn y(&self) -> u8 { byte(self.0, 6) }
}


/// E.g. when event items are dropped to the floor.
#[derive(Clone, Copy)]
pub struct ShowSwirl<'a>(&'a [u8]);

impl<'a> ShowSwirl<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x40));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn effect_type(&self) -> u8 { byte(self.0, 4) }
    pub fn target_object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
}


/// After entering the game with a master class character.
#[derive(Clone, Copy)]
pub struct MasterStatsUpdate<'a>(&'a [u8]);

impl<'a> MasterStatsUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x50));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 32 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn master_level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn master_experience(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 6)) }
    pub fn master_experience_of_next_level(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 14)) }
    pub fn master_level_up_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 22)) }
    pub fn maximum_health(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 24)) }
    pub fn maximum_mana(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 26)) }
    pub fn maximum_shield(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 28)) }
    pub fn maximum_ability(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 30)) }
}


/// After entering the game with a master class character.
#[derive(Clone, Copy)]
pub struct MasterStatsUpdateExtended<'a>(&'a [u8]);

impl<'a> MasterStatsUpdateExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x50));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 40 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn master_level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn master_experience(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 6)) }
    pub fn master_experience_of_next_level(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 14)) }
    pub fn master_level_up_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 22)) }
    pub fn maximum_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 24)) }
    pub fn maximum_mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 28)) }
    pub fn maximum_shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 32)) }
    pub fn maximum_ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 36)) }
}


/// After a master character leveled up.
#[derive(Clone, Copy)]
pub struct MasterCharacterLevelUpdate<'a>(&'a [u8]);

impl<'a> MasterCharacterLevelUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x51));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 20 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn master_level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn gained_master_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn current_master_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn maximum_master_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
    pub fn maximum_health(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn maximum_mana(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 14)) }
    pub fn maximum_shield(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 16)) }
    pub fn maximum_ability(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 18)) }
}


/// After a master character leveled up.
#[derive(Clone, Copy)]
pub struct MasterCharacterLevelUpdateExtended<'a>(&'a [u8]);

impl<'a> MasterCharacterLevelUpdateExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x51));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 28 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn master_level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn gained_master_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn current_master_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn maximum_master_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
    pub fn maximum_health(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn maximum_mana(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn maximum_shield(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
    pub fn maximum_ability(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 24)) }
}


/// After a master skill level has been changed (usually increased).
#[derive(Clone, Copy)]
pub struct MasterSkillLevelUpdate<'a>(&'a [u8]);

impl<'a> MasterSkillLevelUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x52));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 28 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn master_level_up_points(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn master_skill_index(&self) -> u8 { byte(self.0, 8) }
    pub fn master_skill_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn level(&self) -> u8 { byte(self.0, 16) }
    pub fn display_value(&self) -> f32 { f32::from_le_bytes(trozo(self.0, 20)) }
    pub fn display_value_of_next_level(&self) -> f32 { f32::from_le_bytes(trozo(self.0, 24)) }
}


/// Usually after entering the game with a master character.
#[derive(Clone, Copy)]
pub struct MasterSkillList<'a>(&'a [u8]);

impl<'a> MasterSkillList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x53));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn master_skill_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn skills(&self) -> impl Iterator<Item = MasterSkillListMasterSkillEntry<'a>> + use<'a> { parte(self.0, 12, usize::MAX).as_chunks::<12>().0.iter().take(usize::try_from(self.master_skill_count()).unwrap_or(0)).map(|e| MasterSkillListMasterSkillEntry(e)) }
}

/// Un elemento de [`MasterSkillList`].
#[derive(Clone, Copy)]
pub struct MasterSkillListMasterSkillEntry<'a>(&'a [u8]);

impl<'a> MasterSkillListMasterSkillEntry<'a> {
    pub fn master_skill_index(&self) -> u8 { byte(self.0, 0) }
    pub fn level(&self) -> u8 { byte(self.0, 1) }
    pub fn display_value(&self) -> f32 { f32::from_le_bytes(trozo(self.0, 4)) }
    pub fn display_value_of_next_level(&self) -> f32 { f32::from_le_bytes(trozo(self.0, 8)) }
}


/// 
#[derive(Clone, Copy)]
pub struct ServerMessage<'a>(&'a [u8]);

impl<'a> ServerMessage<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x0D, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 3) }
    pub fn message(&self) -> String { texto(self.0, 4, usize::MAX) }
}


pub mod message_type {
    pub const GOLDEN_CENTER: u8 = 0;
    pub const BLUE_NORMAL: u8 = 1;
    pub const GUILD_NOTICE: u8 = 2;
}

/// A game master or the server sends a notice which should scroll across the top of the screen.
#[derive(Clone, Copy)]
pub struct SlideNotice<'a>(&'a [u8]);

impl<'a> SlideNotice<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x0D, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 3) }
    pub fn loop_count(&self) -> u8 { byte(self.0, 4) }
    pub fn loop_delay(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn color(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn speed(&self) -> u8 { byte(self.0, 12) }
    pub fn message(&self) -> String { texto(self.0, 13, usize::MAX) }
}


/// A player requested to join a guild. This message is sent then to the guild master.
#[derive(Clone, Copy)]
pub struct GuildJoinRequest<'a>(&'a [u8]);

impl<'a> GuildJoinRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x50, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn requester_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
}


/// After a guild master responded to a request of a player to join his guild. This message is sent back to the requesting player.
#[derive(Clone, Copy)]
pub struct GuildJoinResponse<'a>(&'a [u8]);

impl<'a> GuildJoinResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x51, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


pub mod guild_join_request_result {
    pub const REFUSED: u8 = 0;
    pub const ACCEPTED: u8 = 1;
    pub const GUILD_FULL: u8 = 2;
    pub const DISCONNECTED: u8 = 3;
    pub const NOT_THE_GUILD_MASTER: u8 = 4;
    pub const ALREADY_HAVE_GUILD: u8 = 5;
    pub const GUILD_MASTER_OR_REQUESTER_IS_BUSY: u8 = 6;
    pub const MINIMUM_LEVEL6: u8 = 7;
    pub const GUILD_MASTER_NOT_IN_GENS: u8 = 161;
    pub const GUILD_MASTER_IN_DIFFERENT_GENS: u8 = 162;
    pub const NOT_IN_GENS_OF_GUILD_MASTER: u8 = 163;
}

/// After a game client requested the list of players of his guild, which is usually the case when the player opens the guild dialog at the game client.
#[derive(Clone, Copy)]
pub struct GuildList<'a>(&'a [u8]);

impl<'a> GuildList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x52, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_in_guild(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn guild_member_count(&self) -> u8 { byte(self.0, 5) }
    pub fn total_score(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn current_score(&self) -> u8 { byte(self.0, 12) }
    pub fn rival_guild_name(&self) -> String { texto(self.0, 13, 8) }
    pub fn members(&self) -> impl Iterator<Item = GuildListGuildMember<'a>> + use<'a> { parte(self.0, 24, usize::MAX).as_chunks::<13>().0.iter().take(usize::from(self.guild_member_count())).map(|e| GuildListGuildMember(e)) }
}

/// Un elemento de [`GuildList`].
#[derive(Clone, Copy)]
pub struct GuildListGuildMember<'a>(&'a [u8]);

impl<'a> GuildListGuildMember<'a> {
    pub fn name(&self) -> String { texto(self.0, 0, 10) }
    pub fn server_id(&self) -> u8 { byte(self.0, 10) }
    pub fn server_id2(&self) -> u8 { byte(self.0, 11) }
    pub fn role(&self) -> u8 { byte(self.0, 12) }
}


/// After a guild master sent a request to kick a player from its guild and the server processed this request.
#[derive(Clone, Copy)]
pub struct GuildKickResponse<'a>(&'a [u8]);

impl<'a> GuildKickResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x53, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


pub mod guild_kick_success {
    pub const FAILED_PASSWORD_INCORRECT: u8 = 0;
    pub const KICK_SUCCEEDED: u8 = 1;
    pub const KICK_FAILED_BECAUSE_PLAYER_IS_NOT_GUILD_MASTER: u8 = 2;
    pub const FAILED: u8 = 3;
    pub const GUILD_DISBAND: u8 = 4;
    pub const GUILD_MEMBER_WITHDRAWN: u8 = 5;
}

/// After a player started talking to the guild master NPC and the player is allowed to create a guild.
#[derive(Clone, Copy)]
pub struct ShowGuildMasterDialog<'a>(&'a [u8]);

impl<'a> ShowGuildMasterDialog<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x54, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 3 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After a player started talking to the guild master NPC and the player proceeds to create a guild.
#[derive(Clone, Copy)]
pub struct ShowGuildCreationDialog<'a>(&'a [u8]);

impl<'a> ShowGuildCreationDialog<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x55, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 3 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After a player requested to create a guild at the guild master NPC.
#[derive(Clone, Copy)]
pub struct GuildCreationResult<'a>(&'a [u8]);

impl<'a> GuildCreationResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x56, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn error(&self) -> u8 { byte(self.0, 4) }
}


pub mod guild_creation_error_type {
    pub const NONE: u8 = 0;
    pub const GUILD_NAME_ALREADY_TAKEN: u8 = 179;
}

/// A player left a guild. This message is sent to the player and all surrounding players.
#[derive(Clone, Copy)]
pub struct GuildMemberLeftGuild<'a>(&'a [u8]);

impl<'a> GuildMemberLeftGuild<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x5D, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn is_guild_master(&self) -> bool { bits(self.0, 3, 1, 7) == 1 }
}


/// A guild master requested a guild war against another guild.
#[derive(Clone, Copy)]
pub struct GuildWarRequestResult<'a>(&'a [u8]);

impl<'a> GuildWarRequestResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x60, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


pub mod request_result {
    pub const GUILD_NOT_FOUND: u8 = 0;
    pub const REQUEST_SENT_TO_GUILD_MASTER: u8 = 1;
    pub const GUILD_MASTER_OFFLINE: u8 = 2;
    pub const NOT_IN_GUILD: u8 = 3;
    pub const FAILED: u8 = 4;
    pub const NOT_THE_GUILD_MASTER: u8 = 5;
    pub const ALREADY_IN_WAR: u8 = 6;
}

/// A guild master requested a guild war against another guild.
#[derive(Clone, Copy)]
pub struct GuildWarRequest<'a>(&'a [u8]);

impl<'a> GuildWarRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x61, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn guild_name(&self) -> String { texto(self.0, 3, 8) }
    pub fn type_(&self) -> u8 { byte(self.0, 11) }
}


/// A guild master requested a guild war against another guild.
#[derive(Clone, Copy)]
pub struct GuildWarDeclared<'a>(&'a [u8]);

impl<'a> GuildWarDeclared<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x62, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn guild_name(&self) -> String { texto(self.0, 3, 8) }
    pub fn type_(&self) -> u8 { byte(self.0, 11) }
    pub fn team_code(&self) -> u8 { byte(self.0, 12) }
}


/// The guild war ended.
#[derive(Clone, Copy)]
pub struct GuildWarEnded<'a>(&'a [u8]);

impl<'a> GuildWarEnded<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x63, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
    pub fn guild_name(&self) -> String { texto(self.0, 4, 8) }
}


pub mod guild_war_result {
    pub const LOST: u8 = 0;
    pub const WON: u8 = 1;
    pub const OTHER_GUILD_MASTER_CANCELLED_WAR: u8 = 2;
    pub const CANCELLED_WAR: u8 = 3;
}

/// The guild war score changed.
#[derive(Clone, Copy)]
pub struct GuildWarScoreUpdate<'a>(&'a [u8]);

impl<'a> GuildWarScoreUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x64, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn score_of_own_guild(&self) -> u8 { byte(self.0, 3) }
    pub fn score_of_enemy_guild(&self) -> u8 { byte(self.0, 4) }
    pub fn type_(&self) -> u8 { byte(self.0, 5) }
}


/// A guild master sent a relationship change request (alliance or hostility) and the server forwards this request to the target guild master.
#[derive(Clone, Copy)]
pub struct GuildRelationshipRequest<'a>(&'a [u8]);

impl<'a> GuildRelationshipRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xE5, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn relationship_type(&self) -> u8 { byte(self.0, 3) }
    pub fn request_type(&self) -> u8 { byte(self.0, 4) }
    pub fn sender_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
}


/// The result of a guild relationship change request (alliance or hostility) is sent back to the requester.
#[derive(Clone, Copy)]
pub struct GuildRelationshipChangeResult<'a>(&'a [u8]);

impl<'a> GuildRelationshipChangeResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xE6, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn relationship_type(&self) -> u8 { byte(self.0, 3) }
    pub fn request_type(&self) -> u8 { byte(self.0, 4) }
    pub fn result(&self) -> u8 { byte(self.0, 5) }
    pub fn guild_master_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
}


pub mod guild_relationship_change_result_type {
    pub const FAILED: u8 = 0;
    pub const SUCCESS: u8 = 1;
    pub const GUILD_NOT_FOUND: u8 = 16;
    pub const FAILED_DURING_CASTLE_SIEGE: u8 = 16;
    pub const NO_AUTHORIZATION: u8 = 17;
    pub const NOT_EXIST_EXTRA_STATUS: u8 = 18;
    pub const NOT_EXIST_EXTRA_TYPE: u8 = 19;
    pub const ALREADY_IN_ALLIANCE: u8 = 21;
    pub const ALREADY_IN_HOSTILITY: u8 = 22;
    pub const GUILD_ALLIANCE_EXISTS: u8 = 23;
    pub const HOSTILE_GUILD_EXISTS: u8 = 24;
    pub const GUILD_ALLIANCE_DOES_NOT_EXIST: u8 = 25;
    pub const HOSTILE_GUILD_DOES_NOT_EXIST: u8 = 26;
    pub const NOT_MASTER_OF_GUILD_ALLIANCE: u8 = 27;
    pub const NOT_GUILD_RIVAL: u8 = 28;
    pub const INCOMPLETE_REQUIREMENTS_TO_CREATE_ALLIANCE: u8 = 29;
    pub const MAXIMUM_NUMBER_OF_GUILDS_IN_ALLIANCE_REACHED: u8 = 30;
    pub const REQUEST_CANCELLED: u8 = 32;
    pub const ALLIANCE_MASTER_NOT_IN_GENS: u8 = 161;
    pub const GUILD_MASTER_NOT_IN_GENS: u8 = 162;
    pub const DIFFERENT_GENS: u8 = 163;
}

/// A player requested the alliance list dialog.
#[derive(Clone, Copy)]
pub struct AllianceList<'a>(&'a [u8]);

impl<'a> AllianceList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xE9, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn guild_count(&self) -> u8 { byte(self.0, 4) }
    pub fn success(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
    pub fn __rival_count(&self) -> u8 { byte(self.0, 6) }
    pub fn __union_count(&self) -> u8 { byte(self.0, 7) }
    pub fn guilds(&self) -> impl Iterator<Item = AllianceListAllianceGuildEntry<'a>> + use<'a> { parte(self.0, 8, usize::MAX).as_chunks::<41>().0.iter().take(usize::from(self.guild_count())).map(|e| AllianceListAllianceGuildEntry(e)) }
}

/// Un elemento de [`AllianceList`].
#[derive(Clone, Copy)]
pub struct AllianceListAllianceGuildEntry<'a>(&'a [u8]);

impl<'a> AllianceListAllianceGuildEntry<'a> {
    pub fn member_count(&self) -> u8 { byte(self.0, 0) }
    pub fn logo(&self) -> &'a [u8] { parte(self.0, 1, 32) }
    pub fn guild_name(&self) -> String { texto(self.0, 33, 8) }
}


/// A guild master sent a message to kick the guild from the alliance and it has been processed.
#[derive(Clone, Copy)]
pub struct RemoveAllianceGuildResult<'a>(&'a [u8]);

impl<'a> RemoveAllianceGuildResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xEB, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn request_type(&self) -> u8 { byte(self.0, 5) }
    pub fn relationship_type(&self) -> u8 { byte(self.0, 6) }
}


/// The server wants to visibly assign a player to a guild, e.g. when two players met each other and one of them is a guild member.
#[derive(Clone, Copy)]
pub struct AssignCharacterToGuild<'a>(&'a [u8]);

impl<'a> AssignCharacterToGuild<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x65, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_count(&self) -> u8 { byte(self.0, 4) }
    pub fn members(&self) -> impl Iterator<Item = AssignCharacterToGuildGuildMemberRelation<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<12>().0.iter().take(usize::from(self.player_count())).map(|e| AssignCharacterToGuildGuildMemberRelation(e)) }
}

/// Un elemento de [`AssignCharacterToGuild`].
#[derive(Clone, Copy)]
pub struct AssignCharacterToGuildGuildMemberRelation<'a>(&'a [u8]);

impl<'a> AssignCharacterToGuildGuildMemberRelation<'a> {
    pub fn guild_id(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 0)) }
    pub fn role(&self) -> u8 { byte(self.0, 4) }
    pub fn guild_type(&self) -> u8 { byte(self.0, 5) }
    pub fn guild_relationship(&self) -> u8 { byte(self.0, 6) }
    pub fn is_player_appearing_new(&self) -> bool { bits(self.0, 7, 1, 7) == 1 }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


/// A game client requested the (public) info of a guild, e.g. when it met a player of previously unknown guild.
#[derive(Clone, Copy)]
pub struct GuildInformation<'a>(&'a [u8]);

impl<'a> GuildInformation<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x66, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 57 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn guild_id(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn guild_type(&self) -> u8 { byte(self.0, 8) }
    pub fn alliance_guild_name(&self) -> String { texto(self.0, 9, 8) }
    pub fn guild_name(&self) -> String { texto(self.0, 17, 8) }
    pub fn logo(&self) -> &'a [u8] { parte(self.0, 25, 32) }
}


/// After the player requested to move money between the vault and inventory.
#[derive(Clone, Copy)]
pub struct VaultMoneyUpdate<'a>(&'a [u8]);

impl<'a> VaultMoneyUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x81, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn vault_money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn inventory_money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// After the player requested to close the vault, this confirmation is sent back to the client.
#[derive(Clone, Copy)]
pub struct VaultClosed<'a>(&'a [u8]);

impl<'a> VaultClosed<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x82, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 3 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After the player requested to open the vault.
#[derive(Clone, Copy)]
pub struct VaultProtectionInformation<'a>(&'a [u8]);

impl<'a> VaultProtectionInformation<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x83, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn protection_state(&self) -> u8 { byte(self.0, 3) }
}


pub mod vault_protection_state {
    pub const UNPROTECTED: u8 = 0;
    pub const LOCKED: u8 = 1;
    pub const UNLOCK_FAILED_BY_WRONG_PIN: u8 = 10;
    pub const SET_PIN_FAILED_BECAUSE_LOCK: u8 = 11;
    pub const UNLOCKED: u8 = 12;
    pub const REMOVE_PIN_FAILED_BY_WRONG_PASSWORD: u8 = 13;
}

/// After the player requested to execute an item crafting, e.g. at the chaos machine.
#[derive(Clone, Copy)]
pub struct ItemCraftingResult<'a>(&'a [u8]);

impl<'a> ItemCraftingResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x86, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
    pub fn item_data(&self) -> &'a [u8] { parte(self.0, 4, usize::MAX) }
}


pub mod crafting_result {
    pub const FAILED: u8 = 0;
    pub const SUCCESS: u8 = 1;
    pub const NOT_ENOUGH_MONEY: u8 = 2;
    pub const TOO_MANY_ITEMS: u8 = 3;
    pub const CHARACTER_LEVEL_TOO_LOW: u8 = 4;
    pub const LACKING_MIX_ITEMS: u8 = 6;
    pub const INCORRECT_MIX_ITEMS: u8 = 7;
    pub const INVALID_ITEM_LEVEL: u8 = 8;
    pub const CHARACTER_CLASS_TOO_LOW: u8 = 9;
    pub const INCORRECT_BLOOD_CASTLE_ITEMS: u8 = 10;
    pub const NOT_ENOUGH_MONEY_FOR_BLOOD_CASTLE: u8 = 11;
}

/// After the items of the crafting dialog changed, e.g. at the chaos machine.
#[derive(Clone, Copy)]
pub struct ItemCraftingPreviewExtended<'a>(&'a [u8]);

impl<'a> ItemCraftingPreviewExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x88, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn mix_type(&self) -> u8 { byte(self.0, 3) }
    pub fn success_rate(&self) -> u8 { byte(self.0, 4) }
    pub fn price(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn mix_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
    pub fn run_count(&self) -> u8 { byte(self.0, 14) }
}


/// After the player entered the game with his character.
#[derive(Clone, Copy)]
pub struct LegacyQuestStateList<'a>(&'a [u8]);

impl<'a> LegacyQuestStateList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xA0, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_count(&self) -> u8 { byte(self.0, 3) }
    /// Elementos de tamano variable, sin interpretar.
    pub fn states(&self) -> &'a [u8] { parte(self.0, 4, usize::MAX) }
    pub fn scroll_of_emperor_state(&self) -> u8 { bits(self.0, 4, 2, 0) }
    pub fn three_treasures_of_mu_state(&self) -> u8 { bits(self.0, 4, 2, 2) }
    pub fn gain_hero_status_state(&self) -> u8 { bits(self.0, 4, 2, 4) }
    pub fn secret_of_dark_stone_state(&self) -> u8 { bits(self.0, 4, 2, 6) }
    pub fn certificate_of_strength_state(&self) -> u8 { bits(self.0, 5, 2, 0) }
    pub fn infiltration_of_barrack_state(&self) -> u8 { bits(self.0, 5, 2, 2) }
    pub fn infiltration_of_refuge_state(&self) -> u8 { bits(self.0, 5, 2, 4) }
    pub fn unused_quest_state(&self) -> u8 { bits(self.0, 5, 2, 6) }
}


/// When the player clicks on the quest npc.
#[derive(Clone, Copy)]
pub struct LegacyQuestStateDialog<'a>(&'a [u8]);

impl<'a> LegacyQuestStateDialog<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xA1, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_index(&self) -> u8 { byte(self.0, 3) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
}


/// As response to the set state request (C1A2).
#[derive(Clone, Copy)]
pub struct LegacySetQuestStateResponse<'a>(&'a [u8]);

impl<'a> LegacySetQuestStateResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xA2, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_index(&self) -> u8 { byte(self.0, 3) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn new_state(&self) -> u8 { byte(self.0, 5) }
}


/// As response to the completed quest of a player in scope.
#[derive(Clone, Copy)]
pub struct LegacyQuestReward<'a>(&'a [u8]);

impl<'a> LegacyQuestReward<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xA3, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn reward(&self) -> u8 { byte(self.0, 5) }
    pub fn count(&self) -> u8 { byte(self.0, 6) }
}


pub mod quest_reward_type {
    pub const LEVEL_UP_POINTS: u8 = 200;
    pub const CHARACTER_EVOLUTION_FIRST_TO_SECOND: u8 = 201;
    pub const LEVEL_UP_POINTS_PER_LEVEL_INCREASE: u8 = 202;
    pub const COMBO_SKILL: u8 = 203;
    pub const CHARACTER_EVOLUTION_SECOND_TO_THIRD: u8 = 204;
}

/// As response when a player opens the quest npc with a running quest which requires monster kills.
#[derive(Clone, Copy)]
pub struct LegacyQuestMonsterKillInfo<'a>(&'a [u8]);

impl<'a> LegacyQuestMonsterKillInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xA4, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn quest_index(&self) -> u8 { byte(self.0, 5) }
    pub fn kills(&self) -> impl Iterator<Item = LegacyQuestMonsterKillInfoMonsterKillInfo<'a>> + use<'a> { parte(self.0, 8, usize::MAX).as_chunks::<8>().0.iter().take(5).map(|e| LegacyQuestMonsterKillInfoMonsterKillInfo(e)) }
}

/// Un elemento de [`LegacyQuestMonsterKillInfo`].
#[derive(Clone, Copy)]
pub struct LegacyQuestMonsterKillInfoMonsterKillInfo<'a>(&'a [u8]);

impl<'a> LegacyQuestMonsterKillInfoMonsterKillInfo<'a> {
    pub fn monster_number(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 0)) }
    pub fn kill_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// After the client sent a PetAttackCommand (as confirmation), or when the previous command finished and the pet is reset to Normal-mode.
#[derive(Clone, Copy)]
pub struct PetMode<'a>(&'a [u8]);

impl<'a> PetMode<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xA7, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn pet(&self) -> u8 { byte(self.0, 3) }
    pub fn pet_command_mode(&self) -> u8 { byte(self.0, 4) }
    pub fn target_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
}


/// After the client sent a PetAttackCommand, the pet attacks automatically. For each attack, the player and all observing players get this message.
#[derive(Clone, Copy)]
pub struct PetAttack<'a>(&'a [u8]);

impl<'a> PetAttack<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xA8, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn pet(&self) -> u8 { byte(self.0, 3) }
    pub fn skill_type(&self) -> u8 { byte(self.0, 4) }
    pub fn owner_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn target_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 7)) }
}


pub mod pet_skill_type {
    pub const SINGLE_TARGET: u8 = 0;
    pub const RANGE: u8 = 1;
}

/// After the client sent a PetInfoRequest for a pet (dark raven, horse).
#[derive(Clone, Copy)]
pub struct PetInfoResponse<'a>(&'a [u8]);

impl<'a> PetInfoResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xA9, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn pet(&self) -> u8 { byte(self.0, 3) }
    pub fn storage(&self) -> u8 { byte(self.0, 4) }
    pub fn item_slot(&self) -> u8 { byte(self.0, 5) }
    pub fn level(&self) -> u8 { byte(self.0, 6) }
    pub fn experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn health(&self) -> u8 { byte(self.0, 12) }
}


/// After the client sent a DuelStartRequest, and it either failed or the requested player sent a response.
#[derive(Clone, Copy)]
pub struct DuelStartResult<'a>(&'a [u8]);

impl<'a> DuelStartResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 17 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn opponent_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn opponent_name(&self) -> String { texto(self.0, 7, 10) }
}


pub mod duel_start_result_type {
    pub const SUCCESS: u8 = 0;
    pub const FAILED_BY_TOO_LOW_LEVEL: u8 = 12;
    pub const FAILED_BY_ERROR: u8 = 14;
    pub const REFUSED: u8 = 15;
    pub const FAILED_BY_NO_FREE_ROOM: u8 = 16;
    pub const FAILED_BY: u8 = 28;
    pub const FAILED_BY_NOT_ENOUGH_MONEY: u8 = 30;
}

/// After another client sent a DuelStartRequest, to ask the requested player for a response.
#[derive(Clone, Copy)]
pub struct DuelStartRequest<'a>(&'a [u8]);

impl<'a> DuelStartRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 16 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn requester_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn requester_name(&self) -> String { texto(self.0, 6, 10) }
}


/// After a duel ended.
#[derive(Clone, Copy)]
pub struct DuelEnd<'a>(&'a [u8]);

impl<'a> DuelEnd<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 17 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn opponent_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn opponent_name(&self) -> String { texto(self.0, 7, 10) }
}


/// When the score of the duel has been changed.
#[derive(Clone, Copy)]
pub struct DuelScore<'a>(&'a [u8]);

impl<'a> DuelScore<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player1_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn player2_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
    pub fn player1_score(&self) -> u8 { byte(self.0, 8) }
    pub fn player2_score(&self) -> u8 { byte(self.0, 9) }
}


/// When the health/shield of the duel players has been changed.
#[derive(Clone, Copy)]
pub struct DuelHealthUpdate<'a>(&'a [u8]);

impl<'a> DuelHealthUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player1_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn player2_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
    pub fn player1_health_percentage(&self) -> u8 { byte(self.0, 8) }
    pub fn player2_health_percentage(&self) -> u8 { byte(self.0, 9) }
    pub fn player1_shield_percentage(&self) -> u8 { byte(self.0, 10) }
    pub fn player2_shield_percentage(&self) -> u8 { byte(self.0, 11) }
}


/// When the client requested the list of the current duel rooms.
#[derive(Clone, Copy)]
pub struct DuelStatus<'a>(&'a [u8]);

impl<'a> DuelStatus<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn rooms(&self) -> impl Iterator<Item = DuelStatusDuelRoomStatus<'a>> + use<'a> { parte(self.0, 4, usize::MAX).as_chunks::<22>().0.iter().take(4).map(|e| DuelStatusDuelRoomStatus(e)) }
}

/// Un elemento de [`DuelStatus`].
#[derive(Clone, Copy)]
pub struct DuelStatusDuelRoomStatus<'a>(&'a [u8]);

impl<'a> DuelStatusDuelRoomStatus<'a> {
    pub fn player1_name(&self) -> String { texto(self.0, 0, 10) }
    pub fn player2_name(&self) -> String { texto(self.0, 10, 10) }
    pub fn duel_running(&self) -> bool { bits(self.0, 20, 1, 0) == 1 }
    pub fn duel_open(&self) -> bool { bits(self.0, 21, 1, 0) == 1 }
}


/// When the duel starts.
#[derive(Clone, Copy)]
pub struct DuelInit<'a>(&'a [u8]);

impl<'a> DuelInit<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 30 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn room_index(&self) -> u8 { byte(self.0, 5) }
    pub fn player1_name(&self) -> String { texto(self.0, 6, 10) }
    pub fn player2_name(&self) -> String { texto(self.0, 16, 10) }
    pub fn player1_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 26)) }
    pub fn player2_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 28)) }
}


/// When the duel starts, after the DuelInit message.
#[derive(Clone, Copy)]
pub struct DuelHealthBarInit<'a>(&'a [u8]);

impl<'a> DuelHealthBarInit<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x0D));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn flag(&self) -> u8 { byte(self.0, 4) }
}


/// When a spectator joins a duel.
#[derive(Clone, Copy)]
pub struct DuelSpectatorAdded<'a>(&'a [u8]);

impl<'a> DuelSpectatorAdded<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x08));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn name(&self) -> String { texto(self.0, 4, 10) }
}


/// When a spectator joins a duel.
#[derive(Clone, Copy)]
pub struct DuelSpectatorRemoved<'a>(&'a [u8]);

impl<'a> DuelSpectatorRemoved<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x0A));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn name(&self) -> String { texto(self.0, 4, 10) }
}


/// When a spectator joins or leaves a duel.
#[derive(Clone, Copy)]
pub struct DuelSpectatorList<'a>(&'a [u8]);

impl<'a> DuelSpectatorList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x0B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u8 { byte(self.0, 4) }
    pub fn spectators(&self) -> impl Iterator<Item = DuelSpectatorListDuelSpectator<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<10>().0.iter().take(10).map(|e| DuelSpectatorListDuelSpectator(e)) }
}

/// Un elemento de [`DuelSpectatorList`].
#[derive(Clone, Copy)]
pub struct DuelSpectatorListDuelSpectator<'a>(&'a [u8]);

impl<'a> DuelSpectatorListDuelSpectator<'a> {
    pub fn name(&self) -> String { texto(self.0, 0, 10) }
}


/// When the duel finished.
#[derive(Clone, Copy)]
pub struct DuelFinished<'a>(&'a [u8]);

impl<'a> DuelFinished<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x0C));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn winner(&self) -> String { texto(self.0, 4, 10) }
    pub fn loser(&self) -> String { texto(self.0, 14, 10) }
}


/// After the client sent a DuelStartRequestSeason3, and it either failed or the requested player sent a response. It's the packet for the clients before Season 4, which don't know the result codes of the DuelStartResult and get the reason of a failure as a message instead.
#[derive(Clone, Copy)]
pub struct DuelStartResultSeason3<'a>(&'a [u8]);

impl<'a> DuelStartResultSeason3<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 16 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
    pub fn opponent_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn opponent_name(&self) -> String { texto(self.0, 6, 10) }
}


pub mod duel_start_result_season3_type {
    pub const NOT_STARTED: u8 = 0;
    pub const STARTED: u8 = 1;
}

/// After a duel ended. It's the packet for the clients before Season 4, which is sent to each of the two duelists with its own data.
#[derive(Clone, Copy)]
pub struct DuelEndSeason3<'a>(&'a [u8]);

impl<'a> DuelEndSeason3<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAB, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn player_name(&self) -> String { texto(self.0, 5, 10) }
}


/// After another client sent a DuelStartRequestSeason3, to ask the requested player for a response. It's the packet for the clients before Season 4.
#[derive(Clone, Copy)]
pub struct DuelStartRequestSeason3<'a>(&'a [u8]);

impl<'a> DuelStartRequestSeason3<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAC, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn requester_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn requester_name(&self) -> String { texto(self.0, 5, 10) }
}


/// When the score of the duel has been changed. It's the packet for the clients before Season 4.
#[derive(Clone, Copy)]
pub struct DuelScoreSeason3<'a>(&'a [u8]);

impl<'a> DuelScoreSeason3<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAD, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player1_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn player2_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn player1_score(&self) -> u8 { byte(self.0, 7) }
    pub fn player2_score(&self) -> u8 { byte(self.0, 8) }
}


/// After a player started a skill which needs to load up, like Nova.
#[derive(Clone, Copy)]
pub struct SkillStageUpdate<'a>(&'a [u8]);

impl<'a> SkillStageUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBA, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn skill_number(&self) -> u8 { byte(self.0, 5) }
    pub fn stage(&self) -> u8 { byte(self.0, 6) }
}


/// The state of the crywolf event changed, or the player entered the crywolf map. It should only be sent to players on the crywolf map, because the client loads the terrain of the occupation state for its current map.
#[derive(Clone, Copy)]
pub struct CrywolfInfo<'a>(&'a [u8]);

impl<'a> CrywolfInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn occupation(&self) -> u8 { byte(self.0, 4) }
    pub fn state(&self) -> u8 { byte(self.0, 5) }
}


pub mod occupation_state {
    pub const PEACE: u8 = 0;
    pub const OCCUPIED: u8 = 1;
    pub const WAR: u8 = 2;
}

pub mod crywolf_state {
    pub const NONE: u8 = 0;
    pub const NOTIFY1: u8 = 1;
    pub const NOTIFY2: u8 = 2;
    pub const READY: u8 = 3;
    pub const START: u8 = 4;
    pub const END: u8 = 5;
    pub const END_CYCLE: u8 = 6;
}

/// Every two seconds while the altars can be contracted and during the battle.
#[derive(Clone, Copy)]
pub struct CrywolfStatueAndAltarInfo<'a>(&'a [u8]);

impl<'a> CrywolfStatueAndAltarInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn statue_health_percent(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn altar1_state(&self) -> u8 { byte(self.0, 8) }
    pub fn altar2_state(&self) -> u8 { byte(self.0, 9) }
    pub fn altar3_state(&self) -> u8 { byte(self.0, 10) }
    pub fn altar4_state(&self) -> u8 { byte(self.0, 11) }
    pub fn altar5_state(&self) -> u8 { byte(self.0, 12) }
}


/// The player requested to contract an altar.
#[derive(Clone, Copy)]
pub struct CrywolfContractResult<'a>(&'a [u8]);

impl<'a> CrywolfContractResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn altar_state(&self) -> u8 { byte(self.0, 5) }
    pub fn altar_key(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
}


/// Every 20 seconds during the battle.
#[derive(Clone, Copy)]
pub struct CrywolfLeftTime<'a>(&'a [u8]);

impl<'a> CrywolfLeftTime<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn hours(&self) -> u8 { byte(self.0, 4) }
    pub fn minutes(&self) -> u8 { byte(self.0, 5) }
}


/// Every five seconds during the battle.
#[derive(Clone, Copy)]
pub struct CrywolfBossMonsterInfo<'a>(&'a [u8]);

impl<'a> CrywolfBossMonsterInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn balgass_health_percent(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn dark_elf_count(&self) -> u8 { byte(self.0, 8) }
}


/// The crywolf event ended, after the CrywolfInfo with the state End.
#[derive(Clone, Copy)]
pub struct CrywolfPersonalRank<'a>(&'a [u8]);

impl<'a> CrywolfPersonalRank<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn rank(&self) -> u8 { byte(self.0, 4) }
    pub fn experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


pub mod crywolf_rank {
    pub const D: u8 = 0;
    pub const C: u8 = 1;
    pub const B: u8 = 2;
    pub const A: u8 = 3;
    pub const S: u8 = 4;
}

/// The crywolf event ended, after the CrywolfInfo with the state End.
#[derive(Clone, Copy)]
pub struct CrywolfHeroList<'a>(&'a [u8]);

impl<'a> CrywolfHeroList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x08));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn hero_count(&self) -> u8 { byte(self.0, 4) }
    pub fn heroes(&self) -> impl Iterator<Item = CrywolfHeroListHero<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<20>().0.iter().take(usize::from(self.hero_count())).map(|e| CrywolfHeroListHero(e)) }
}

/// Un elemento de [`CrywolfHeroList`].
#[derive(Clone, Copy)]
pub struct CrywolfHeroListHero<'a>(&'a [u8]);

impl<'a> CrywolfHeroListHero<'a> {
    pub fn rank(&self) -> u8 { byte(self.0, 0) }
    pub fn name(&self) -> String { texto(self.0, 1, 10) }
    pub fn score(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn character_class(&self) -> u8 { byte(self.0, 16) }
}


/// The player opened a crafting dialog and requested the chaos rate benefit of the crywolf event.
#[derive(Clone, Copy)]
pub struct CrywolfBenefitPlusChaosRate<'a>(&'a [u8]);

impl<'a> CrywolfBenefitPlusChaosRate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x09));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn plus_chaos_rate(&self) -> u8 { byte(self.0, 4) }
}


/// A ballista of the crywolf event attacks an area.
#[derive(Clone, Copy)]
pub struct CrywolfRegionMonsterAttack<'a>(&'a [u8]);

impl<'a> CrywolfRegionMonsterAttack<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBD, Some(0x0C));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn monster_number(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn source_x(&self) -> u8 { byte(self.0, 6) }
    pub fn source_y(&self) -> u8 { byte(self.0, 7) }
    pub fn target_x(&self) -> u8 { byte(self.0, 8) }
    pub fn target_y(&self) -> u8 { byte(self.0, 9) }
}


/// The player requested to enter the illusion temple event.
#[derive(Clone, Copy)]
pub struct IllusionTempleEnterResult<'a>(&'a [u8]);

impl<'a> IllusionTempleEnterResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// The player is in the illusion temple event and the server sends a cyclic update.
#[derive(Clone, Copy)]
pub struct IllusionTempleState<'a>(&'a [u8]);

impl<'a> IllusionTempleState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn remaining_seconds(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn relic_carrier_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 8) }
    pub fn position_y(&self) -> u8 { byte(self.0, 9) }
    pub fn allied_forces_points(&self) -> u8 { byte(self.0, 10) }
    pub fn illusion_forces_points(&self) -> u8 { byte(self.0, 11) }
    pub fn my_team(&self) -> u8 { byte(self.0, 12) }
    pub fn party_count(&self) -> u8 { byte(self.0, 13) }
    pub fn team_mates(&self) -> impl Iterator<Item = IllusionTempleStateIllusionTempleTeamMate<'a>> + use<'a> { parte(self.0, 14, usize::MAX).as_chunks::<6>().0.iter().take(usize::MAX).map(|e| IllusionTempleStateIllusionTempleTeamMate(e)) }
}

/// Un elemento de [`IllusionTempleState`].
#[derive(Clone, Copy)]
pub struct IllusionTempleStateIllusionTempleTeamMate<'a>(&'a [u8]);

impl<'a> IllusionTempleStateIllusionTempleTeamMate<'a> {
    pub fn player_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
    pub fn map_number(&self) -> u8 { byte(self.0, 2) }
    pub fn position_x(&self) -> u8 { byte(self.0, 3) }
    pub fn position_y(&self) -> u8 { byte(self.0, 4) }
}


/// A player requested to use a specific skill in the illusion temple event.
#[derive(Clone, Copy)]
pub struct IllusionTempleSkillUsageResult<'a>(&'a [u8]);

impl<'a> IllusionTempleSkillUsageResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn skill_number(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn source_object_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn target_object_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
}


/// ?
#[derive(Clone, Copy)]
pub struct IllusionTempleUserCount<'a>(&'a [u8]);

impl<'a> IllusionTempleUserCount<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn user_count1(&self) -> u8 { byte(self.0, 4) }
    pub fn user_count2(&self) -> u8 { byte(self.0, 5) }
    pub fn user_count3(&self) -> u8 { byte(self.0, 6) }
    pub fn user_count4(&self) -> u8 { byte(self.0, 7) }
    pub fn user_count5(&self) -> u8 { byte(self.0, 8) }
    pub fn user_count6(&self) -> u8 { byte(self.0, 9) }
}


/// The illusion temple event ended.
#[derive(Clone, Copy)]
pub struct IllusionTempleResult<'a>(&'a [u8]);

impl<'a> IllusionTempleResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn team1_points(&self) -> u8 { byte(self.0, 4) }
    pub fn team2_points(&self) -> u8 { byte(self.0, 5) }
    pub fn player_count(&self) -> u8 { byte(self.0, 6) }
    pub fn players(&self) -> impl Iterator<Item = IllusionTempleResultPlayerResult<'a>> + use<'a> { parte(self.0, 7, usize::MAX).as_chunks::<20>().0.iter().take(usize::from(self.player_count())).map(|e| IllusionTempleResultPlayerResult(e)) }
}

/// Un elemento de [`IllusionTempleResult`].
#[derive(Clone, Copy)]
pub struct IllusionTempleResultPlayerResult<'a>(&'a [u8]);

impl<'a> IllusionTempleResultPlayerResult<'a> {
    pub fn name(&self) -> String { texto(self.0, 0, 10) }
    pub fn map_number(&self) -> u8 { byte(self.0, 10) }
    pub fn team(&self) -> u8 { byte(self.0, 11) }
    pub fn class(&self) -> u8 { byte(self.0, 12) }
    pub fn added_experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
}


/// ?
#[derive(Clone, Copy)]
pub struct IllusionTempleSkillPointUpdate<'a>(&'a [u8]);

impl<'a> IllusionTempleSkillPointUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_points(&self) -> u8 { byte(self.0, 4) }
}


/// ?
#[derive(Clone, Copy)]
pub struct IllusionTempleSkillEnded<'a>(&'a [u8]);

impl<'a> IllusionTempleSkillEnded<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_number(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn object_index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
}


/// ?
#[derive(Clone, Copy)]
pub struct IllusionTempleHolyItemRelics<'a>(&'a [u8]);

impl<'a> IllusionTempleHolyItemRelics<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x08));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 16 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn user_index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn name(&self) -> String { texto(self.0, 6, 10) }
}


/// The state of an illusion temple event changed, e.g. when the battle starts.
#[derive(Clone, Copy)]
pub struct IllusionTempleEventState<'a>(&'a [u8]);

impl<'a> IllusionTempleEventState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x09));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn temple_number(&self) -> u8 { byte(self.0, 4) }
    pub fn state(&self) -> u8 { byte(self.0, 5) }
}


pub mod event_state {
    pub const WAITING_ROOM: u8 = 0;
    pub const PREPARATION: u8 = 1;
    pub const BATTLE_STARTED: u8 = 2;
    pub const ENDED: u8 = 3;
}

/// ?
#[derive(Clone, Copy)]
pub struct IllusionTempleSkillEnd<'a>(&'a [u8]);

impl<'a> IllusionTempleSkillEnd<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn temple_number(&self) -> u8 { byte(self.0, 4) }
    pub fn state(&self) -> u8 { byte(self.0, 5) }
}


/// The player applied chain lightning to a target and the server calculated the hits.
#[derive(Clone, Copy)]
pub struct ChainLightningHitInfo<'a>(&'a [u8]);

impl<'a> ChainLightningHitInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0A));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_number(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn player_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn target_count(&self) -> u8 { byte(self.0, 8) }
    pub fn targets(&self) -> impl Iterator<Item = ChainLightningHitInfoChainTarget<'a>> + use<'a> { parte(self.0, 10, usize::MAX).as_chunks::<2>().0.iter().take(usize::from(self.target_count())).map(|e| ChainLightningHitInfoChainTarget(e)) }
}

/// Un elemento de [`ChainLightningHitInfo`].
#[derive(Clone, Copy)]
pub struct ChainLightningHitInfoChainTarget<'a>(&'a [u8]);

impl<'a> ChainLightningHitInfoChainTarget<'a> {
    pub fn target_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
}


/// After the player opened the lucky coin registration dialog of the NPC Delgado, which requests the count of the registered coins.
#[derive(Clone, Copy)]
pub struct LuckyCoinCountResponse<'a>(&'a [u8]);

impl<'a> LuckyCoinCountResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// After the player requested to register a lucky coin at the NPC Delgado.
#[derive(Clone, Copy)]
pub struct LuckyCoinRegistrationResponse<'a>(&'a [u8]);

impl<'a> LuckyCoinRegistrationResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0C));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


pub mod lucky_coin_registration_result {
    pub const NOT_ENOUGH_ITEMS: u8 = 0;
    pub const REGISTERED: u8 = 1;
    pub const ALREADY_APPLIED: u8 = 100;
}

/// After the player requested to exchange lucky coins for an item at the NPC Delgado.
#[derive(Clone, Copy)]
pub struct LuckyCoinExchangeResponse<'a>(&'a [u8]);

impl<'a> LuckyCoinExchangeResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0D));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


pub mod lucky_coin_exchange_result {
    pub const NOT_ENOUGH_ITEMS: u8 = 0;
    pub const EXCHANGED: u8 = 1;
    pub const INVENTORY_FULL: u8 = 2;
}

/// The player requested to enter the doppelganger event through the NPC Lugard.
#[derive(Clone, Copy)]
pub struct DoppelgangerEnterResult<'a>(&'a [u8]);

impl<'a> DoppelgangerEnterResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0E));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


pub mod enter_result {
    pub const SUCCESS: u8 = 0;
    pub const FAILED: u8 = 1;
    pub const ALREADY_STARTED: u8 = 2;
    pub const PLAYER_KILLER: u8 = 3;
    pub const ENTRANCE_AVAILABLE: u8 = 4;
}

/// The position of the most advanced monster on the path to the magic circle changed during the doppelganger event.
#[derive(Clone, Copy)]
pub struct DoppelgangerMonsterPosition<'a>(&'a [u8]);

impl<'a> DoppelgangerMonsterPosition<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0F));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn position(&self) -> u8 { byte(self.0, 4) }
}


/// The state of the doppelganger event changed.
#[derive(Clone, Copy)]
pub struct DoppelgangerStateUpdate<'a>(&'a [u8]);

impl<'a> DoppelgangerStateUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x10));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
}


pub mod doppelganger_state {
    pub const WAITING: u8 = 0;
    pub const READY: u8 = 1;
    pub const PLAYING: u8 = 2;
    pub const ENDED: u8 = 3;
}

/// The ice walker appeared on or disappeared from the path during the doppelganger event.
#[derive(Clone, Copy)]
pub struct DoppelgangerIceWalkerState<'a>(&'a [u8]);

impl<'a> DoppelgangerIceWalkerState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x11));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn position(&self) -> u8 { byte(self.0, 5) }
}


pub mod ice_walker_state {
    pub const APPEARED: u8 = 0;
    pub const DISAPPEARED: u8 = 1;
}

/// Periodically (every second) while the doppelganger event is running.
#[derive(Clone, Copy)]
pub struct DoppelgangerPlayInfo<'a>(&'a [u8]);

impl<'a> DoppelgangerPlayInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x12));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn remaining_seconds(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn player_count(&self) -> u8 { byte(self.0, 6) }
    pub fn player_positions(&self) -> impl Iterator<Item = DoppelgangerPlayInfoPlayerPosition<'a>> + use<'a> { parte(self.0, 8, usize::MAX).as_chunks::<4>().0.iter().take(usize::from(self.player_count())).map(|e| DoppelgangerPlayInfoPlayerPosition(e)) }
}

/// Un elemento de [`DoppelgangerPlayInfo`].
#[derive(Clone, Copy)]
pub struct DoppelgangerPlayInfoPlayerPosition<'a>(&'a [u8]);

impl<'a> DoppelgangerPlayInfoPlayerPosition<'a> {
    pub fn player_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
    pub fn map_number(&self) -> u8 { byte(self.0, 2) }
    pub fn position(&self) -> u8 { byte(self.0, 3) }
}


/// The doppelganger event ended for the player.
#[derive(Clone, Copy)]
pub struct DoppelgangerResult<'a>(&'a [u8]);

impl<'a> DoppelgangerResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x13));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn reward_experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


pub mod result_type {
    pub const SUCCESS: u8 = 0;
    pub const FAILED: u8 = 1;
    pub const MONSTERS_REACHED_MAGIC_CIRCLE: u8 = 2;
}

/// A monster reached the magic circle during the doppelganger event.
#[derive(Clone, Copy)]
pub struct DoppelgangerMonsterGoal<'a>(&'a [u8]);

impl<'a> DoppelgangerMonsterGoal<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x14));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn maximum_goal_count(&self) -> u8 { byte(self.0, 4) }
    pub fn goal_count(&self) -> u8 { byte(self.0, 5) }
}


/// The server validated or changed the status of the MU Helper.
#[derive(Clone, Copy)]
pub struct MuHelperStatusUpdate<'a>(&'a [u8]);

impl<'a> MuHelperStatusUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x51));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn consume_money(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn pause_status(&self) -> bool { bits(self.0, 12, 1, 0) == 1 }
}


/// The server saved the users MU Helper data.
#[derive(Clone, Copy)]
pub struct MuHelperConfigurationData<'a>(&'a [u8]);

impl<'a> MuHelperConfigurationData<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAE, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 261 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn helper_data(&self) -> &'a [u8] { parte(self.0, 4, 257) }
}


/// After entering the game with a character.
#[derive(Clone, Copy)]
pub struct MessengerInitialization<'a>(&'a [u8]);

impl<'a> MessengerInitialization<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC0, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn letter_count(&self) -> u8 { byte(self.0, 4) }
    pub fn maximum_letter_count(&self) -> u8 { byte(self.0, 5) }
    pub fn friend_count(&self) -> u8 { byte(self.0, 6) }
    pub fn friends(&self) -> impl Iterator<Item = MessengerInitializationFriend<'a>> + use<'a> { parte(self.0, 7, usize::MAX).as_chunks::<11>().0.iter().take(usize::from(self.friend_count())).map(|e| MessengerInitializationFriend(e)) }
}

/// Un elemento de [`MessengerInitialization`].
#[derive(Clone, Copy)]
pub struct MessengerInitializationFriend<'a>(&'a [u8]);

impl<'a> MessengerInitializationFriend<'a> {
    pub fn name(&self) -> String { texto(self.0, 0, 10) }
    pub fn server_id(&self) -> u8 { byte(self.0, 10) }
}


/// After a friend has been added to the friend list.
#[derive(Clone, Copy)]
pub struct FriendAdded<'a>(&'a [u8]);

impl<'a> FriendAdded<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC1, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn friend_name(&self) -> String { texto(self.0, 4, 10) }
    pub fn server_id(&self) -> u8 { byte(self.0, 14) }
}


/// After a player has requested to add another player as friend. This other player gets this message.
#[derive(Clone, Copy)]
pub struct FriendRequest<'a>(&'a [u8]);

impl<'a> FriendRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC2, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn requester(&self) -> String { texto(self.0, 3, 10) }
}


/// After a friend has been removed from the friend list.
#[derive(Clone, Copy)]
pub struct FriendDeleted<'a>(&'a [u8]);

impl<'a> FriendDeleted<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC3, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn friend_name(&self) -> String { texto(self.0, 4, 10) }
}


/// After a friend has been added to the friend list.
#[derive(Clone, Copy)]
pub struct FriendOnlineStateUpdate<'a>(&'a [u8]);

impl<'a> FriendOnlineStateUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC4, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn friend_name(&self) -> String { texto(self.0, 3, 10) }
    pub fn server_id(&self) -> u8 { byte(self.0, 13) }
}


/// After the player requested to send a letter to another player.
#[derive(Clone, Copy)]
pub struct LetterSendResponse<'a>(&'a [u8]);

impl<'a> LetterSendResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC5, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn letter_id(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


pub mod letter_send_request_result {
    pub const TRY_AGAIN: u8 = 0;
    pub const SUCCESS: u8 = 1;
    pub const MAILBOX_FULL: u8 = 2;
    pub const RECEIVER_NOT_EXISTS: u8 = 3;
    pub const CANT_SEND_TO_YOURSELF: u8 = 4;
    pub const NOT_ENOUGH_MONEY: u8 = 7;
}

/// After a letter has been received or after the player entered the game with a character.
#[derive(Clone, Copy)]
pub struct AddLetter<'a>(&'a [u8]);

impl<'a> AddLetter<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC6, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 107 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn letter_index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn sender_name(&self) -> String { texto(self.0, 6, 10) }
    pub fn timestamp(&self) -> String { texto(self.0, 16, 30) }
    pub fn subject(&self) -> String { texto(self.0, 46, 60) }
    pub fn state(&self) -> u8 { byte(self.0, 106) }
}


pub mod letter_state {
    pub const READ: u8 = 0;
    pub const UNREAD: u8 = 1;
    pub const NEW: u8 = 2;
}

/// After the player requested to read a letter.
#[derive(Clone, Copy)]
pub struct OpenLetter<'a>(&'a [u8]);

impl<'a> OpenLetter<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC7, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 28 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn letter_index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn message_size(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn sender_appearance(&self) -> &'a [u8] { parte(self.0, 8, 18) }
    pub fn rotation(&self) -> u8 { byte(self.0, 26) }
    pub fn animation(&self) -> u8 { byte(self.0, 27) }
    pub fn message(&self) -> String { texto(self.0, 28, usize::MAX) }
}


/// After the player requested to read a letter.
#[derive(Clone, Copy)]
pub struct OpenLetterExtended<'a>(&'a [u8]);

impl<'a> OpenLetterExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC7, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 50 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn letter_index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn sender_appearance(&self) -> &'a [u8] { parte(self.0, 6, 42) }
    pub fn rotation(&self) -> u8 { byte(self.0, 48) }
    pub fn animation(&self) -> u8 { byte(self.0, 49) }
    pub fn message(&self) -> String { texto(self.0, 50, usize::MAX) }
}


/// After a letter has been deleted by the request of the player.
#[derive(Clone, Copy)]
pub struct RemoveLetter<'a>(&'a [u8]);

impl<'a> RemoveLetter<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xC8, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn request_successful(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn letter_index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
}


/// The player is invited to join a chat room on the chat server.
#[derive(Clone, Copy)]
pub struct ChatRoomConnectionInfo<'a>(&'a [u8]);

impl<'a> ChatRoomConnectionInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xCA, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 36 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn chat_server_ip(&self) -> String { texto(self.0, 3, 15) }
    pub fn chat_room_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 18)) }
    pub fn authentication_token(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
    pub fn type_(&self) -> u8 { byte(self.0, 24) }
    pub fn friend_name(&self) -> String { texto(self.0, 25, 10) }
    pub fn success(&self) -> bool { bits(self.0, 35, 1, 0) == 1 }
}


/// The player requested to add another player to his friend list and the server processed this request.
#[derive(Clone, Copy)]
pub struct FriendInvitationResult<'a>(&'a [u8]);

impl<'a> FriendInvitationResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xCB, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn request_id(&self) -> u32 { u32::from_be_bytes(trozo(self.0, 4)) }
}


/// After the game client requested the list of event quests after entering the game. It seems to be sent only if the character is not a member of a Gen.
#[derive(Clone, Copy)]
pub struct QuestEventResponse<'a>(&'a [u8]);

impl<'a> QuestEventResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quests(&self) -> impl Iterator<Item = QuestIdentification<'a>> + use<'a> { parte(self.0, 4, usize::MAX).as_chunks::<4>().0.iter().take(2).map(|e| QuestIdentification(e)) }
}


/// After the game client requested the list of available quests through an NPC dialog.
#[derive(Clone, Copy)]
pub struct AvailableQuests<'a>(&'a [u8]);

impl<'a> AvailableQuests<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x0A));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_npc_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn quest_count(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn quests(&self) -> impl Iterator<Item = QuestIdentification<'a>> + use<'a> { parte(self.0, 8, usize::MAX).as_chunks::<4>().0.iter().take(usize::from(self.quest_count())).map(|e| QuestIdentification(e)) }
}


/// After the game client clicked on a quest in the quest list, proceeded with a quest or refused to start a quest.
#[derive(Clone, Copy)]
pub struct QuestStepInfo<'a>(&'a [u8]);

impl<'a> QuestStepInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x0B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_step_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn quest_group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
}


/// First, after the game client requested to initialize a quest and the quest is already active. Second, after the game client requested the next quest step.
#[derive(Clone, Copy)]
pub struct QuestProgress<'a>(&'a [u8]);

impl<'a> QuestProgress<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x0C));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 141 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn quest_group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn condition_count(&self) -> u8 { byte(self.0, 8) }
    pub fn reward_count(&self) -> u8 { byte(self.0, 9) }
    pub fn random_reward_count(&self) -> u8 { byte(self.0, 10) }
    pub fn conditions(&self) -> impl Iterator<Item = QuestCondition<'a>> + use<'a> { parte(self.0, 11, usize::MAX).as_chunks::<26>().0.iter().take(usize::from(self.condition_count())).map(|e| QuestCondition(e)) }
    pub fn rewards(&self) -> impl Iterator<Item = QuestReward<'a>> + use<'a> { parte(self.0, 141, usize::MAX).as_chunks::<22>().0.iter().take(usize::from(self.reward_count())).map(|e| QuestReward(e)) }
}


/// First, after the game client requested to initialize a quest and the quest is already active. Second, after the game client requested the next quest step.
#[derive(Clone, Copy)]
pub struct QuestProgressExtended<'a>(&'a [u8]);

impl<'a> QuestProgressExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x0C));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 152 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn condition_count(&self) -> u8 { byte(self.0, 5) }
    pub fn reward_count(&self) -> u8 { byte(self.0, 6) }
    pub fn random_reward_count(&self) -> u8 { byte(self.0, 7) }
    pub fn quest_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn quest_group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
    pub fn conditions(&self) -> impl Iterator<Item = QuestConditionExtended<'a>> + use<'a> { parte(self.0, 12, usize::MAX).as_chunks::<28>().0.iter().take(usize::from(self.condition_count())).map(|e| QuestConditionExtended(e)) }
    pub fn rewards(&self) -> impl Iterator<Item = QuestRewardExtended<'a>> + use<'a> { parte(self.0, 152, usize::MAX).as_chunks::<24>().0.iter().take(usize::from(self.reward_count())).map(|e| QuestRewardExtended(e)) }
}


/// The server acknowledges the completion of a quest, or refuses it because the rewards don't fit.
#[derive(Clone, Copy)]
pub struct QuestCompletionResponse<'a>(&'a [u8]);

impl<'a> QuestCompletionResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x0D));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn quest_group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn result(&self) -> u8 { byte(self.0, 8) }
}


pub mod quest_completion_result {
    pub const NOT_COMPLETED: u8 = 0;
    pub const COMPLETED: u8 = 1;
    pub const ZEN_LIMIT_REACHED: u8 = 2;
    pub const INVENTORY_FULL: u8 = 3;
}

/// The server acknowledges the requested cancellation of a quest.
#[derive(Clone, Copy)]
pub struct QuestCancelled<'a>(&'a [u8]);

impl<'a> QuestCancelled<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x0F));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn quest_group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
}


/// After the game client requested the list of all quests which are currently in progress or accepted.
#[derive(Clone, Copy)]
pub struct QuestStateList<'a>(&'a [u8]);

impl<'a> QuestStateList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x1A));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_count(&self) -> u8 { byte(self.0, 4) }
    pub fn quests(&self) -> impl Iterator<Item = QuestIdentification<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<4>().0.iter().take(usize::from(self.quest_count())).map(|e| QuestIdentification(e)) }
}


/// After the game client requested it, when the player opened the quest menu and clicked on a quest.
#[derive(Clone, Copy)]
pub struct QuestState<'a>(&'a [u8]);

impl<'a> QuestState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x1B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 141 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn quest_group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn condition_count(&self) -> u8 { byte(self.0, 8) }
    pub fn reward_count(&self) -> u8 { byte(self.0, 9) }
    pub fn random_reward_count(&self) -> u8 { byte(self.0, 10) }
    pub fn conditions(&self) -> impl Iterator<Item = QuestCondition<'a>> + use<'a> { parte(self.0, 11, usize::MAX).as_chunks::<26>().0.iter().take(usize::from(self.condition_count())).map(|e| QuestCondition(e)) }
    pub fn rewards(&self) -> impl Iterator<Item = QuestReward<'a>> + use<'a> { parte(self.0, 141, usize::MAX).as_chunks::<22>().0.iter().take(usize::from(self.reward_count())).map(|e| QuestReward(e)) }
}


/// After the game client requested it, when the player opened the quest menu and clicked on a quest.
#[derive(Clone, Copy)]
pub struct QuestStateExtended<'a>(&'a [u8]);

impl<'a> QuestStateExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x1B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 152 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn condition_count(&self) -> u8 { byte(self.0, 5) }
    pub fn reward_count(&self) -> u8 { byte(self.0, 6) }
    pub fn random_reward_count(&self) -> u8 { byte(self.0, 7) }
    pub fn quest_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn quest_group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
    pub fn conditions(&self) -> impl Iterator<Item = QuestConditionExtended<'a>> + use<'a> { parte(self.0, 12, usize::MAX).as_chunks::<28>().0.iter().take(usize::from(self.condition_count())).map(|e| QuestConditionExtended(e)) }
    pub fn rewards(&self) -> impl Iterator<Item = QuestRewardExtended<'a>> + use<'a> { parte(self.0, 152, usize::MAX).as_chunks::<24>().0.iter().take(usize::from(self.reward_count())).map(|e| QuestRewardExtended(e)) }
}


/// The server acknowledges the requested opening of an npc dialog.
#[derive(Clone, Copy)]
pub struct OpenNpcDialog<'a>(&'a [u8]);

impl<'a> OpenNpcDialog<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF9, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn npc_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn gens_contribution_points(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// After the player requested to join a gens at one of the gens NPCs.
#[derive(Clone, Copy)]
pub struct GensJoinResponse<'a>(&'a [u8]);

impl<'a> GensJoinResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF8, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn gens_type(&self) -> u8 { byte(self.0, 5) }
}


pub mod gens_join_result {
    pub const SUCCESS: u8 = 0;
    pub const ALREADY_JOINED: u8 = 1;
    pub const LEFT_RECENTLY: u8 = 2;
    pub const LEVEL_TOO_LOW: u8 = 3;
    pub const GUILD_IN_DIFFERENT_GENS: u8 = 4;
    pub const GUILD_MASTER_NOT_IN_GENS: u8 = 5;
    pub const IN_PARTY: u8 = 6;
    pub const GUILD_ALLIANCE_MEMBER: u8 = 7;
}

/// After the player requested to leave the gens at one of the gens NPCs.
#[derive(Clone, Copy)]
pub struct GensLeaveResponse<'a>(&'a [u8]);

impl<'a> GensLeaveResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF8, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


pub mod gens_leave_result {
    pub const SUCCESS: u8 = 0;
    pub const NOT_JOINED: u8 = 1;
    pub const GUILD_MASTER_CANNOT_LEAVE: u8 = 2;
    pub const DIFFERENT_GENS_NPC: u8 = 3;
}

/// The server wants to visibly assign players to their gens, e.g. when two players met each other, or when a player joined or left a gens.
#[derive(Clone, Copy)]
pub struct AssignCharactersToGens<'a>(&'a [u8]);

impl<'a> AssignCharactersToGens<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF8, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_count(&self) -> u8 { byte(self.0, 5) }
    pub fn members(&self) -> impl Iterator<Item = AssignCharactersToGensGensMemberRelation<'a>> + use<'a> { parte(self.0, 6, usize::MAX).as_chunks::<16>().0.iter().take(usize::from(self.player_count())).map(|e| AssignCharactersToGensGensMemberRelation(e)) }
}

/// Un elemento de [`AssignCharactersToGens`].
#[derive(Clone, Copy)]
pub struct AssignCharactersToGensGensMemberRelation<'a>(&'a [u8]);

impl<'a> AssignCharactersToGensGensMemberRelation<'a> {
    pub fn gens_type(&self) -> u8 { byte(self.0, 0) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 1)) }
    pub fn ranking_position(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn rank(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn contribution_points(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
}


/// After the player entered the game world, joined or left a gens, or requested the gens ranking.
#[derive(Clone, Copy)]
pub struct GensInfo<'a>(&'a [u8]);

impl<'a> GensInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF8, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn gens_type(&self) -> u8 { byte(self.0, 4) }
    pub fn ranking_position(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn rank(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn contribution_points(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn next_rank_contribution_points(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
}


/// After the player requested the gens ranking reward at one of the gens NPCs.
#[derive(Clone, Copy)]
pub struct GensRewardResponse<'a>(&'a [u8]);

impl<'a> GensRewardResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF8, Some(0x0A));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


pub mod gens_reward_result {
    pub const SUCCESS: u8 = 0;
    pub const OUTSIDE_REWARD_PERIOD: u8 = 1;
    pub const NOT_ELIGIBLE: u8 = 2;
    pub const INVENTORY_FULL: u8 = 3;
    pub const ALREADY_CLAIMED: u8 = 4;
    pub const DIFFERENT_GENS_NPC: u8 = 5;
    pub const NOT_JOINED: u8 = 6;
}

/// The player requested to enter the devil square mini game through the Charon NPC.
#[derive(Clone, Copy)]
pub struct DevilSquareEnterResult<'a>(&'a [u8]);

impl<'a> DevilSquareEnterResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x90, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


/// The player requests to get the current opening state of a mini game event, by clicking on an ticket item.
#[derive(Clone, Copy)]
pub struct MiniGameOpeningState<'a>(&'a [u8]);

impl<'a> MiniGameOpeningState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x91, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn game_type(&self) -> u8 { byte(self.0, 3) }
    pub fn remaining_entering_time_minutes(&self) -> u8 { byte(self.0, 4) }
    pub fn user_count(&self) -> u8 { byte(self.0, 5) }
    pub fn remaining_entering_time_minutes_low(&self) -> u8 { byte(self.0, 6) }
}


/// The state of a mini game event is about to change in 30 seconds.
#[derive(Clone, Copy)]
pub struct UpdateMiniGameState<'a>(&'a [u8]);

impl<'a> UpdateMiniGameState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x92, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 3) }
}


pub mod mini_game_type_state {
    pub const DEVIL_SQUARE_CLOSED: u8 = 0;
    pub const DEVIL_SQUARE_OPENED: u8 = 1;
    pub const DEVIL_SQUARE_RUNNING: u8 = 2;
    pub const BLOOD_CASTLE_CLOSED: u8 = 3;
    pub const BLOOD_CASTLE_OPENED: u8 = 4;
    pub const BLOOD_CASTLE_ENDING: u8 = 5;
    pub const BLOOD_CASTLE_FINISHED: u8 = 6;
    pub const BLOOD_CASTLE_CONGRATULATIONS: u8 = 7;
    pub const CHAOS_CASTLE_CLOSED: u8 = 10;
    pub const CHAOS_CASTLE_OPENED: u8 = 11;
    pub const CHAOS_CASTLE_ENDING: u8 = 12;
    pub const CHAOS_CASTLE_FINISHED: u8 = 13;
    pub const DOPPELGANGER_ENTRANCE_CLOSING: u8 = 16;
    pub const DOPPELGANGER_STARTING: u8 = 17;
    pub const DOPPELGANGER_ICE_WALKER_COUNTDOWN: u8 = 18;
    pub const DOPPELGANGER_ENDING: u8 = 19;
}

/// A mini game ended and the score table is sent to the player.
#[derive(Clone, Copy)]
pub struct MiniGameScoreTable<'a>(&'a [u8]);

impl<'a> MiniGameScoreTable<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x93, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_rank(&self) -> u8 { byte(self.0, 3) }
    pub fn result_count(&self) -> u8 { byte(self.0, 4) }
    pub fn results(&self) -> impl Iterator<Item = MiniGameScoreTableResultItem<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<24>().0.iter().take(usize::from(self.result_count())).map(|e| MiniGameScoreTableResultItem(e)) }
}

/// Un elemento de [`MiniGameScoreTable`].
#[derive(Clone, Copy)]
pub struct MiniGameScoreTableResultItem<'a>(&'a [u8]);

impl<'a> MiniGameScoreTableResultItem<'a> {
    pub fn player_name(&self) -> String { texto(self.0, 0, 10) }
    pub fn total_score(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn bonus_experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn bonus_money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
}


/// The blood castle mini game ended and the score of the player is sent to the player.
#[derive(Clone, Copy)]
pub struct BloodCastleScore<'a>(&'a [u8]);

impl<'a> BloodCastleScore<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x93, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 29 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn type_(&self) -> u8 { byte(self.0, 4) }
    pub fn player_name(&self) -> String { texto(self.0, 5, 10) }
    pub fn total_score(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 17)) }
    pub fn bonus_experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 21)) }
    pub fn bonus_money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 25)) }
}


/// The chaos castle mini game ended and the score of the player is sent to the player.
#[derive(Clone, Copy)]
pub struct ChaosCastleScore<'a>(&'a [u8]);

impl<'a> ChaosCastleScore<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x93, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 29 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn type_(&self) -> u8 { byte(self.0, 4) }
    pub fn player_name(&self) -> String { texto(self.0, 5, 10) }
    pub fn monster_kill_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 17)) }
    pub fn bonus_experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 21)) }
    pub fn player_kill_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 25)) }
}


/// The player requested to enter the blood castle mini game through the Archangel Messenger NPC.
#[derive(Clone, Copy)]
pub struct BloodCastleEnterResult<'a>(&'a [u8]);

impl<'a> BloodCastleEnterResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x9A, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


/// The state of a blood castle event is about to change.
#[derive(Clone, Copy)]
pub struct BloodCastleState<'a>(&'a [u8]);

impl<'a> BloodCastleState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x9B, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 3) }
    pub fn remain_second(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn max_monster(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn cur_monster(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn item_owner_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
    pub fn item_level(&self) -> u8 { byte(self.0, 12) }
}


pub mod status {
    pub const BLOOD_CASTLE_STARTED: u8 = 0;
    pub const BLOOD_CASTLE_GATE_NOT_DESTROYED: u8 = 1;
    pub const BLOOD_CASTLE_ENDED: u8 = 2;
    pub const BLOOD_CASTLE_GATE_DESTROYED: u8 = 4;
    pub const CHAOS_CASTLE_STARTED: u8 = 5;
    pub const CHAOS_CASTLE_RUNNING: u8 = 6;
    pub const CHAOS_CASTLE_ENDED: u8 = 7;
    pub const CHAOS_CASTLE_STAGE_ONE: u8 = 8;
    pub const CHAOS_CASTLE_STAGE_TWO: u8 = 9;
    pub const CHAOS_CASTLE_STAGE_THREE: u8 = 10;
}

/// The player requested to enter the chaos castle mini game by using the 'Armor of Guardsman' item.
#[derive(Clone, Copy)]
pub struct ChaosCastleEnterResult<'a>(&'a [u8]);

impl<'a> ChaosCastleEnterResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAF, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// The state of event is about to change.
#[derive(Clone, Copy)]
pub struct MapEventState<'a>(&'a [u8]);

impl<'a> MapEventState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x0B, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn enable(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
    pub fn event(&self) -> u8 { byte(self.0, 4) }
}


pub mod events {
    pub const RED_DRAGON: u8 = 1;
    pub const GOLDEN_DRAGON: u8 = 3;
}

/// After the client requested the list of available chat commands. One message is sent for each command which is available to the player.
#[derive(Clone, Copy)]
pub struct AvailableChatCommand<'a>(&'a [u8]);

impl<'a> AvailableChatCommand<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF5, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 345 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn index(&self) -> u8 { byte(self.0, 5) }
    pub fn count(&self) -> u8 { byte(self.0, 6) }
    pub fn minimum_character_status(&self) -> u8 { byte(self.0, 7) }
    pub fn parameter_count(&self) -> u8 { byte(self.0, 8) }
    pub fn command(&self) -> String { texto(self.0, 9, 32) }
    pub fn name(&self) -> String { texto(self.0, 41, 48) }
    pub fn description(&self) -> String { texto(self.0, 89, 256) }
    pub fn parameters(&self) -> impl Iterator<Item = AvailableChatCommandChatCommandParameter<'a>> + use<'a> { parte(self.0, 345, usize::MAX).as_chunks::<152>().0.iter().take(usize::from(self.parameter_count())).map(|e| AvailableChatCommandChatCommandParameter(e)) }
}

/// Un elemento de [`AvailableChatCommand`].
#[derive(Clone, Copy)]
pub struct AvailableChatCommandChatCommandParameter<'a>(&'a [u8]);

impl<'a> AvailableChatCommandChatCommandParameter<'a> {
    pub fn is_required(&self) -> bool { bits(self.0, 0, 1, 0) == 1 }
    pub fn type_(&self) -> u8 { byte(self.0, 1) }
    pub fn name(&self) -> String { texto(self.0, 2, 32) }
    pub fn short_name(&self) -> String { texto(self.0, 34, 20) }
    pub fn valid_values(&self) -> String { texto(self.0, 54, 48) }
    pub fn value_reference(&self) -> u8 { byte(self.0, 102) }
    pub fn has_range(&self) -> bool { bits(self.0, 103, 1, 0) == 1 }
    pub fn minimum(&self) -> u64 { u64::from_le_bytes(trozo(self.0, 104)) }
    pub fn maximum(&self) -> u64 { u64::from_le_bytes(trozo(self.0, 112)) }
    pub fn value_reference_group_with(&self) -> String { texto(self.0, 120, 32) }
}


/// After the client requested the Discord integration info, and after the player unlinked the account.
#[derive(Clone, Copy)]
pub struct DiscordIntegrationInfo<'a>(&'a [u8]);

impl<'a> DiscordIntegrationInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF5, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 224 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_account_linked(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn is_guild_chat_bridged(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
    pub fn is_alliance_chat_bridged(&self) -> bool { bits(self.0, 6, 1, 0) == 1 }
    pub fn is_world_chat_bridged(&self) -> bool { bits(self.0, 7, 1, 0) == 1 }
    pub fn rich_presence_application_id(&self) -> String { texto(self.0, 8, 20) }
    pub fn rich_presence_large_image_key(&self) -> String { texto(self.0, 28, 32) }
    pub fn rich_presence_small_image_key(&self) -> String { texto(self.0, 60, 32) }
    pub fn invite_url(&self) -> String { texto(self.0, 92, 100) }
    pub fn linked_user_name(&self) -> String { texto(self.0, 192, 32) }
}


/// After the client requested a code to link the account to a Discord user.
#[derive(Clone, Copy)]
pub struct DiscordLinkCode<'a>(&'a [u8]);

impl<'a> DiscordLinkCode<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF5, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 16 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn link_code(&self) -> String { texto(self.0, 5, 10) }
    pub fn valid_minutes(&self) -> u8 { byte(self.0, 15) }
}


pub mod discord_link_code_result {
    pub const SUCCESS: u8 = 0;
    pub const NOT_AVAILABLE: u8 = 1;
    pub const TOO_SOON: u8 = 2;
}

/// Right after the client sent a RoundTripRequest.
#[derive(Clone, Copy)]
pub struct RoundTripResponse<'a>(&'a [u8]);

impl<'a> RoundTripResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF5, Some(0x0D));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn token(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// A message was written outside of the game, e.g. in a Discord channel which is bound to the chat of a guild, an alliance or the world chat. It's only sent to clients which requested the DiscordIntegrationInfo before; other clients get it as normal chat message, with a prefix in front of the sender.
#[derive(Clone, Copy)]
pub struct ExternalChatMessage<'a>(&'a [u8]);

impl<'a> ExternalChatMessage<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF5, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 55 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn source(&self) -> u8 { byte(self.0, 5) }
    pub fn scope(&self) -> u8 { byte(self.0, 6) }
    pub fn sender_name(&self) -> String { texto(self.0, 7, 48) }
    pub fn message(&self) -> String { texto(self.0, 55, usize::MAX) }
}


pub mod external_chat_source {
    pub const DISCORD: u8 = 0;
}

pub mod external_chat_scope {
    pub const GUILD: u8 = 0;
    pub const ALLIANCE: u8 = 1;
    pub const WORLD: u8 = 2;
}

/// After the character entered the game world, when the client is the open source client.
#[derive(Clone, Copy)]
pub struct WarpListExtended<'a>(&'a [u8]);

impl<'a> WarpListExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF5, Some(0x09));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u8 { byte(self.0, 5) }
    pub fn warps(&self) -> impl Iterator<Item = WarpListExtendedWarpListEntry<'a>> + use<'a> { parte(self.0, 6, usize::MAX).as_chunks::<44>().0.iter().take(usize::from(self.count())).map(|e| WarpListExtendedWarpListEntry(e)) }
}

/// Un elemento de [`WarpListExtended`].
#[derive(Clone, Copy)]
pub struct WarpListExtendedWarpListEntry<'a>(&'a [u8]);

impl<'a> WarpListExtendedWarpListEntry<'a> {
    pub fn index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
    pub fn map_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 2)) }
    pub fn level_requirement(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn costs(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn name(&self) -> String { texto(self.0, 12, 32) }
}


/// Right after the WarpListExtended, when the client is the open source client and at least one warp of the list requires a minimum master level or a minimum number of resets. It contains only the warps which have such a requirement.
#[derive(Clone, Copy)]
pub struct WarpRequirementsExtended<'a>(&'a [u8]);

impl<'a> WarpRequirementsExtended<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF5, Some(0x0B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u8 { byte(self.0, 5) }
    pub fn requirements(&self) -> impl Iterator<Item = WarpRequirementsExtendedWarpRequirementEntry<'a>> + use<'a> { parte(self.0, 6, usize::MAX).as_chunks::<8>().0.iter().take(usize::from(self.count())).map(|e| WarpRequirementsExtendedWarpRequirementEntry(e)) }
}

/// Un elemento de [`WarpRequirementsExtended`].
#[derive(Clone, Copy)]
pub struct WarpRequirementsExtendedWarpRequirementEntry<'a>(&'a [u8]);

impl<'a> WarpRequirementsExtendedWarpRequirementEntry<'a> {
    pub fn index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 0)) }
    pub fn master_level(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 2)) }
    pub fn resets(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// The player receives the result of registering Rena or Event Chips at the Golden Archer NPC.
#[derive(Clone, Copy)]
pub struct EventChipRegistrationResult<'a>(&'a [u8]);

impl<'a> EventChipRegistrationResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x94, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
    pub fn registered_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn remaining_inventory_count(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn muto_number2(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
    pub fn muto_number3(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 12)) }
}


/// After the player requested the current castle siege status from a castle siege npc.
#[derive(Clone, Copy)]
pub struct CastleSiegeStatusResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeStatusResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 46 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn state(&self) -> u8 { byte(self.0, 5) }
    pub fn start_year(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
    pub fn start_month(&self) -> u8 { byte(self.0, 8) }
    pub fn start_day(&self) -> u8 { byte(self.0, 9) }
    pub fn start_hour(&self) -> u8 { byte(self.0, 10) }
    pub fn start_minute(&self) -> u8 { byte(self.0, 11) }
    pub fn end_year(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 12)) }
    pub fn end_month(&self) -> u8 { byte(self.0, 14) }
    pub fn end_day(&self) -> u8 { byte(self.0, 15) }
    pub fn end_hour(&self) -> u8 { byte(self.0, 16) }
    pub fn end_minute(&self) -> u8 { byte(self.0, 17) }
    pub fn siege_start_year(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 18)) }
    pub fn siege_start_month(&self) -> u8 { byte(self.0, 20) }
    pub fn siege_start_day(&self) -> u8 { byte(self.0, 21) }
    pub fn siege_start_hour(&self) -> u8 { byte(self.0, 22) }
    pub fn siege_start_minute(&self) -> u8 { byte(self.0, 23) }
    pub fn guild_name(&self) -> String { texto(self.0, 24, 8) }
    pub fn guild_master_name(&self) -> String { texto(self.0, 32, 10) }
    pub fn remaining_time(&self) -> u32 { u32::from_be_bytes(trozo(self.0, 42)) }
}


/// After the player requested to register his guild for the next castle siege.
#[derive(Clone, Copy)]
pub struct CastleSiegeRegistrationResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeRegistrationResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn guild_name(&self) -> String { texto(self.0, 5, 8) }
}


/// After the player requested to un-register his guild from the next castle siege.
#[derive(Clone, Copy)]
pub struct CastleSiegeUnregisterResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeUnregisterResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 14 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn is_giving_up(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
    pub fn guild_name(&self) -> String { texto(self.0, 6, 8) }
}


/// After the player requested the current registration state of his guild.
#[derive(Clone, Copy)]
pub struct CastleSiegeRegistrationStateResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeRegistrationStateResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 19 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn guild_name(&self) -> String { texto(self.0, 5, 8) }
    pub fn guild_mark_count(&self) -> u32 { u32::from_be_bytes(trozo(self.0, 13)) }
    pub fn is_giving_up(&self) -> bool { bits(self.0, 17, 1, 0) == 1 }
    pub fn registration_rank(&self) -> u8 { byte(self.0, 18) }
}


/// After the player submitted a guild mark for the castle siege registration.
#[derive(Clone, Copy)]
pub struct CastleSiegeMarkRegistrationResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeMarkRegistrationResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 17 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn guild_name(&self) -> String { texto(self.0, 5, 8) }
    pub fn guild_mark_count(&self) -> u32 { u32::from_be_bytes(trozo(self.0, 13)) }
}


/// After the player requested to buy a castle siege defense structure (gate or statue).
#[derive(Clone, Copy)]
pub struct CastleSiegeDefenseBuyResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeDefenseBuyResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 16 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn npc_number(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn npc_index(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
}


/// After the player requested to repair a castle siege defense structure (gate or statue).
#[derive(Clone, Copy)]
pub struct CastleSiegeDefenseRepairResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeDefenseRepairResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn npc_number(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn npc_index(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn current_hp(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn max_hp(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
}


/// After the player requested to upgrade a castle siege defense structure (gate or statue).
#[derive(Clone, Copy)]
pub struct CastleSiegeDefenseUpgradeResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeDefenseUpgradeResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn npc_number(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn npc_index(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn npc_upgrade_type(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn npc_upgrade_value(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
}


/// After the guild master opened the castle npc to manage the castle taxes.
#[derive(Clone, Copy)]
pub struct CastleSiegeTaxInfoResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeTaxInfoResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x08));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn tax_rate_chaos_machine(&self) -> u8 { byte(self.0, 5) }
    pub fn tax_rate_normal(&self) -> u8 { byte(self.0, 6) }
    pub fn treasury(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 7)) }
}


/// After the guild master changed the tax rate.
#[derive(Clone, Copy)]
pub struct CastleSiegeTaxChangeResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeTaxChangeResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x09));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn tax_type(&self) -> u8 { byte(self.0, 5) }
    pub fn tax_value(&self) -> u32 { u32::from_be_bytes(trozo(self.0, 6)) }
}


/// After the guild master requested to withdraw tax money from the castle treasury.
#[derive(Clone, Copy)]
pub struct CastleSiegeTributeWithdrawResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeTributeWithdrawResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x10));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn money(&self) -> u64 { u64::from_be_bytes(trozo(self.0, 5)) }
}


/// After a player talks to the lever of a castle gate.
#[derive(Clone, Copy)]
pub struct CastleSiegeGateInterfaceResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeGateInterfaceResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x11));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn gate_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
}


/// After a guild member of the castle owner requested to toggle a castle gate.
#[derive(Clone, Copy)]
pub struct CastleSiegeGateOperateResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeGateOperateResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x12));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn is_open(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
    pub fn gate_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
}


/// A castle gate is opened or closed.
#[derive(Clone, Copy)]
pub struct CastleSiegeGateStateNotification<'a>(&'a [u8]);

impl<'a> CastleSiegeGateStateNotification<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x13));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_open(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
    pub fn gate_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
}


/// A player starts or stops occupying a castle crown switch.
#[derive(Clone, Copy)]
pub struct CastleSiegeCrownSwitchState<'a>(&'a [u8]);

impl<'a> CastleSiegeCrownSwitchState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x14));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn switch_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn player_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
    pub fn state(&self) -> u8 { byte(self.0, 8) }
}


/// The server updates the access state of the castle crown during the siege.
#[derive(Clone, Copy)]
pub struct CastleSiegeCrownAccessState<'a>(&'a [u8]);

impl<'a> CastleSiegeCrownAccessState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x15));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn accumulated_time_ms(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// The server updates the state of the castle crown during the siege.
#[derive(Clone, Copy)]
pub struct CastleSiegeCrownStateUpdate<'a>(&'a [u8]);

impl<'a> CastleSiegeCrownStateUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x16));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
}


/// The server notifies all players that the castle siege battle has started or ended.
#[derive(Clone, Copy)]
pub struct CastleSiegeBattleStartEnd<'a>(&'a [u8]);

impl<'a> CastleSiegeBattleStartEnd<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x17));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_started(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
}


/// A guild starts accessing the crown or successfully takes ownership of the castle.
#[derive(Clone, Copy)]
pub struct CastleSiegeBattleProcess<'a>(&'a [u8]);

impl<'a> CastleSiegeBattleProcess<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x18));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn guild_name(&self) -> String { texto(self.0, 5, 8) }
}


/// The server notifies the player of which siege side (attacker/defender) they are on.
#[derive(Clone, Copy)]
pub struct CastleSiegeJoinSideNotification<'a>(&'a [u8]);

impl<'a> CastleSiegeJoinSideNotification<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x19));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn side(&self) -> u8 { byte(self.0, 4) }
}


/// The castle owner changes a server-wide chaos machine or store tax rate.
#[derive(Clone, Copy)]
pub struct CastleSiegeTaxRateNotification<'a>(&'a [u8]);

impl<'a> CastleSiegeTaxRateNotification<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x1A));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn tax_type(&self) -> u8 { byte(self.0, 4) }
    pub fn tax_rate(&self) -> u8 { byte(self.0, 5) }
}


/// The server responds to a Castle Siege mini-map request.
#[derive(Clone, Copy)]
pub struct CastleSiegeMiniMapResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeMiniMapResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x1B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// An alliance master sends a command during the Castle Siege battle.
#[derive(Clone, Copy)]
pub struct CastleSiegeGuildCommand<'a>(&'a [u8]);

impl<'a> CastleSiegeGuildCommand<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x1D));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn team(&self) -> u8 { byte(self.0, 4) }
    pub fn position_x(&self) -> u8 { byte(self.0, 5) }
    pub fn position_y(&self) -> u8 { byte(self.0, 6) }
    pub fn command(&self) -> u8 { byte(self.0, 7) }
}


/// The server sends the remaining Castle Siege battle time.
#[derive(Clone, Copy)]
pub struct CastleSiegeRemainingTime<'a>(&'a [u8]);

impl<'a> CastleSiegeRemainingTime<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x1E));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn hour(&self) -> u8 { byte(self.0, 4) }
    pub fn minute(&self) -> u8 { byte(self.0, 5) }
}


/// The castle owner requests to change public access to the Castle Siege hunting zone.
#[derive(Clone, Copy)]
pub struct CastleSiegeHuntingZoneEntranceSettingResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeHuntingZoneEntranceSettingResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x1F));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn is_public(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
}


/// The server sends information about a Castle Siege crown switch.
#[derive(Clone, Copy)]
pub struct CastleSiegeSwitchInfo<'a>(&'a [u8]);

impl<'a> CastleSiegeSwitchInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB2, Some(0x20));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 27 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn switch_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn is_occupied(&self) -> bool { bits(self.0, 6, 1, 0) == 1 }
    pub fn join_side(&self) -> u8 { byte(self.0, 7) }
    pub fn guild_name(&self) -> String { texto(self.0, 8, 8) }
    pub fn user_name(&self) -> String { texto(self.0, 16, 11) }
}


/// After the guild master requested the list of all castle siege statues and gates.
#[derive(Clone, Copy)]
pub struct CastleSiegeNpcList<'a>(&'a [u8]);

impl<'a> CastleSiegeNpcList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB3, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn npc_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn npc_list(&self) -> impl Iterator<Item = CastleSiegeNpcListCastleSiegeNpcInfo<'a>> + use<'a> { parte(self.0, 12, usize::MAX).as_chunks::<28>().0.iter().take(usize::try_from(self.npc_count()).unwrap_or(0)).map(|e| CastleSiegeNpcListCastleSiegeNpcInfo(e)) }
}

/// Un elemento de [`CastleSiegeNpcList`].
#[derive(Clone, Copy)]
pub struct CastleSiegeNpcListCastleSiegeNpcInfo<'a>(&'a [u8]);

impl<'a> CastleSiegeNpcListCastleSiegeNpcInfo<'a> {
    pub fn npc_number(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 0)) }
    pub fn npc_index(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn defense_upgrade_level(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn regeneration_level(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn max_hp(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn current_hp(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 24) }
    pub fn position_y(&self) -> u8 { byte(self.0, 25) }
    pub fn is_alive(&self) -> bool { bits(self.0, 26, 1, 0) == 1 }
}


/// After the guild master requested the list of guilds registered for the next siege.
#[derive(Clone, Copy)]
pub struct CastleSiegeRegisteredGuildList<'a>(&'a [u8]);

impl<'a> CastleSiegeRegisteredGuildList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB4, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn guild_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn guilds(&self) -> impl Iterator<Item = CastleSiegeRegisteredGuildListRegisteredGuildEntry<'a>> + use<'a> { parte(self.0, 12, usize::MAX).as_chunks::<14>().0.iter().take(usize::try_from(self.guild_count()).unwrap_or(0)).map(|e| CastleSiegeRegisteredGuildListRegisteredGuildEntry(e)) }
}

/// Un elemento de [`CastleSiegeRegisteredGuildList`].
#[derive(Clone, Copy)]
pub struct CastleSiegeRegisteredGuildListRegisteredGuildEntry<'a>(&'a [u8]);

impl<'a> CastleSiegeRegisteredGuildListRegisteredGuildEntry<'a> {
    pub fn guild_name(&self) -> String { texto(self.0, 0, 8) }
    pub fn guild_mark_count(&self) -> u32 { u32::from_be_bytes(trozo(self.0, 8)) }
    pub fn is_giving_up(&self) -> bool { bits(self.0, 12, 1, 0) == 1 }
    pub fn sequence_number(&self) -> u8 { byte(self.0, 13) }
}


/// After the guild master requested the list of all guilds in the current castle siege.
#[derive(Clone, Copy)]
pub struct CastleSiegeGuildList<'a>(&'a [u8]);

impl<'a> CastleSiegeGuildList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB5, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn guild_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn guilds(&self) -> impl Iterator<Item = CastleSiegeGuildListCastleSiegeGuildEntry<'a>> + use<'a> { parte(self.0, 12, usize::MAX).as_chunks::<16>().0.iter().take(usize::try_from(self.guild_count()).unwrap_or(0)).map(|e| CastleSiegeGuildListCastleSiegeGuildEntry(e)) }
}

/// Un elemento de [`CastleSiegeGuildList`].
#[derive(Clone, Copy)]
pub struct CastleSiegeGuildListCastleSiegeGuildEntry<'a>(&'a [u8]);

impl<'a> CastleSiegeGuildListCastleSiegeGuildEntry<'a> {
    pub fn side(&self) -> u8 { byte(self.0, 0) }
    pub fn is_involved(&self) -> bool { bits(self.0, 1, 1, 0) == 1 }
    pub fn guild_name(&self) -> String { texto(self.0, 2, 8) }
    pub fn score(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
}


/// The server pushes same-side player positions to an online Castle Siege alliance master, on a periodic timer while the siege is active.
#[derive(Clone, Copy)]
pub struct CastleSiegeMiniMapPlayerPositions<'a>(&'a [u8]);

impl<'a> CastleSiegeMiniMapPlayerPositions<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB6, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn players(&self) -> impl Iterator<Item = CastleSiegeMiniMapPlayerPositionsMiniMapPlayerPosition<'a>> + use<'a> { parte(self.0, 8, usize::MAX).as_chunks::<2>().0.iter().take(usize::try_from(self.player_count()).unwrap_or(0)).map(|e| CastleSiegeMiniMapPlayerPositionsMiniMapPlayerPosition(e)) }
}

/// Un elemento de [`CastleSiegeMiniMapPlayerPositions`].
#[derive(Clone, Copy)]
pub struct CastleSiegeMiniMapPlayerPositionsMiniMapPlayerPosition<'a>(&'a [u8]);

impl<'a> CastleSiegeMiniMapPlayerPositionsMiniMapPlayerPosition<'a> {
    pub fn position_x(&self) -> u8 { byte(self.0, 0) }
    pub fn position_y(&self) -> u8 { byte(self.0, 1) }
}


/// The server sends the siege machine interface to a player who is operating the machine.
#[derive(Clone, Copy)]
pub struct CastleSiegeMachineInterface<'a>(&'a [u8]);

impl<'a> CastleSiegeMachineInterface<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB7, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn machine_type(&self) -> u8 { byte(self.0, 5) }
    pub fn npc_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 6)) }
}


/// After the player fired a siege machine (catapult).
#[derive(Clone, Copy)]
pub struct CastleSiegeMachineUseResult<'a>(&'a [u8]);

impl<'a> CastleSiegeMachineUseResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB7, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn npc_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn machine_type(&self) -> u8 { byte(self.0, 7) }
    pub fn target_x(&self) -> u8 { byte(self.0, 8) }
    pub fn target_y(&self) -> u8 { byte(self.0, 9) }
}


/// The server notifies the player of the impact region of a siege machine.
#[derive(Clone, Copy)]
pub struct CastleSiegeMachineRegionNotify<'a>(&'a [u8]);

impl<'a> CastleSiegeMachineRegionNotify<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB7, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn machine_type(&self) -> u8 { byte(self.0, 4) }
    pub fn target_x(&self) -> u8 { byte(self.0, 5) }
    pub fn target_y(&self) -> u8 { byte(self.0, 6) }
}


/// The creation stage of a Castle Siege Life Stone advances.
#[derive(Clone, Copy)]
pub struct CastleSiegeLifeStoneBuildTime<'a>(&'a [u8]);

impl<'a> CastleSiegeLifeStoneBuildTime<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB9, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn npc_index(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn build_time(&self) -> u8 { byte(self.0, 6) }
}


/// After the client requested the guild logo of the current castle owner.
#[derive(Clone, Copy)]
pub struct CastleSiegeOwnerLogo<'a>(&'a [u8]);

impl<'a> CastleSiegeOwnerLogo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB9, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 36 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn logo(&self) -> &'a [u8] { parte(self.0, 4, 32) }
}


/// The server sends information about the hunting zone guard configuration.
#[derive(Clone, Copy)]
pub struct CastleSiegeHuntingZoneGuardInfo<'a>(&'a [u8]);

impl<'a> CastleSiegeHuntingZoneGuardInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB9, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 20 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn is_enabled(&self) -> bool { bits(self.0, 5, 1, 0) == 1 }
    pub fn current_price(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn max_price(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn unit_price(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
}


/// A player requests to enter the Castle Siege hunting zone.
#[derive(Clone, Copy)]
pub struct CastleSiegeHuntingZoneEnterResponse<'a>(&'a [u8]);

impl<'a> CastleSiegeHuntingZoneEnterResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB9, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// The server pushes alive gate and Guardian Statue positions to an online Castle Siege alliance master, on a periodic timer while the siege is active.
#[derive(Clone, Copy)]
pub struct CastleSiegeMiniMapNpcPositions<'a>(&'a [u8]);

impl<'a> CastleSiegeMiniMapNpcPositions<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBB, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn npc_count(&self) -> u8 { byte(self.0, 4) }
    pub fn npcs(&self) -> impl Iterator<Item = CastleSiegeMiniMapNpcPositionsMiniMapNpcPosition<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<3>().0.iter().take(usize::from(self.npc_count())).map(|e| CastleSiegeMiniMapNpcPositionsMiniMapNpcPosition(e)) }
}

/// Un elemento de [`CastleSiegeMiniMapNpcPositions`].
#[derive(Clone, Copy)]
pub struct CastleSiegeMiniMapNpcPositionsMiniMapNpcPosition<'a>(&'a [u8]);

impl<'a> CastleSiegeMiniMapNpcPositionsMiniMapNpcPosition<'a> {
    pub fn npc_type(&self) -> u8 { byte(self.0, 0) }
    pub fn position_x(&self) -> u8 { byte(self.0, 1) }
    pub fn position_y(&self) -> u8 { byte(self.0, 2) }
}


/// The player requests state information from the Kanturu gateway NPC.
#[derive(Clone, Copy)]
pub struct KanturuStateInfo<'a>(&'a [u8]);

impl<'a> KanturuStateInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn detail_state(&self) -> u8 { byte(self.0, 5) }
    pub fn can_enter(&self) -> bool { bits(self.0, 6, 1, 0) == 1 }
    pub fn user_count(&self) -> u8 { byte(self.0, 7) }
    pub fn remain_seconds(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


pub mod state_type {
    pub const NONE: u8 = 0;
    pub const STANDBY: u8 = 1;
    pub const MAYA_BATTLE: u8 = 2;
    pub const NIGHTMARE_BATTLE: u8 = 3;
    pub const TOWER: u8 = 4;
    pub const END: u8 = 5;
}

/// The player attempted to enter the Kanturu event through the gateway NPC.
#[derive(Clone, Copy)]
pub struct KanturuEnterResult<'a>(&'a [u8]);

impl<'a> KanturuEnterResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// The Kanturu event transitions to a new phase or sub-phase.
#[derive(Clone, Copy)]
pub struct KanturuStateChange<'a>(&'a [u8]);

impl<'a> KanturuStateChange<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn detail_state(&self) -> u8 { byte(self.0, 5) }
}


/// The Kanturu event ends with a victory or defeat outcome.
#[derive(Clone, Copy)]
pub struct KanturuBattleResult<'a>(&'a [u8]);

impl<'a> KanturuBattleResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


pub mod battle_result {
    pub const FAILURE: u8 = 0;
    pub const VICTORY: u8 = 1;
}

/// A timed phase begins in the Kanturu event.
#[derive(Clone, Copy)]
pub struct KanturuTimeLimit<'a>(&'a [u8]);

impl<'a> KanturuTimeLimit<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn time_limit_milliseconds(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// The Maya body executes a wide-area attack during the Maya battle phase.
#[derive(Clone, Copy)]
pub struct KanturuMayaWideAreaAttack<'a>(&'a [u8]);

impl<'a> KanturuMayaWideAreaAttack<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 7 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn obj_class_h(&self) -> u8 { byte(self.0, 4) }
    pub fn obj_class_l(&self) -> u8 { byte(self.0, 5) }
    pub fn type_(&self) -> u8 { byte(self.0, 6) }
}


pub mod attack_type {
    pub const STORM: u8 = 0;
    pub const RAIN: u8 = 1;
}

/// A monster is killed or the player count changes during the Kanturu event.
#[derive(Clone, Copy)]
pub struct KanturuMonsterUserCount<'a>(&'a [u8]);

impl<'a> KanturuMonsterUserCount<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn monster_count(&self) -> u8 { byte(self.0, 4) }
    pub fn user_count(&self) -> u8 { byte(self.0, 5) }
}


/// The player requested the state of the raklion event.
#[derive(Clone, Copy)]
pub struct RaklionStateInfo<'a>(&'a [u8]);

impl<'a> RaklionStateInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x10));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn detail_state(&self) -> u8 { byte(self.0, 5) }
    pub fn can_enter(&self) -> bool { bits(self.0, 6, 1, 0) == 1 }
    pub fn remaining_seconds(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


pub mod raklion_state {
    pub const IDLE: u8 = 0;
    pub const NOTIFY1: u8 = 1;
    pub const STANDBY: u8 = 2;
    pub const NOTIFY2: u8 = 3;
    pub const READY: u8 = 4;
    pub const START_BATTLE: u8 = 5;
    pub const NOTIFY3: u8 = 6;
    pub const CLOSE_DOOR: u8 = 7;
    pub const ALL_USER_DIE: u8 = 8;
    pub const NOTIFY4: u8 = 9;
    pub const END: u8 = 10;
    pub const DETAIL_STATE: u8 = 11;
}

/// The player entered one of the raklion maps.
#[derive(Clone, Copy)]
pub struct RaklionCurrentState<'a>(&'a [u8]);

impl<'a> RaklionCurrentState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x11));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn detail_state(&self) -> u8 { byte(self.0, 5) }
}


/// The state of the raklion event or of Selupan changed.
#[derive(Clone, Copy)]
pub struct RaklionStateChange<'a>(&'a [u8]);

impl<'a> RaklionStateChange<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x12));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn detail_state(&self) -> u8 { byte(self.0, 5) }
}


/// The battle against Selupan ended.
#[derive(Clone, Copy)]
pub struct RaklionBattleResult<'a>(&'a [u8]);

impl<'a> RaklionBattleResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x13));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// A monster performs a special skill, e.g. Selupan.
#[derive(Clone, Copy)]
pub struct MonsterSkillAnimation<'a>(&'a [u8]);

impl<'a> MonsterSkillAnimation<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x69, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn skill_number(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn attacker_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn target_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
}


/// The player requested to enter the imperial guardian event, or entered the next zone of it.
#[derive(Clone, Copy)]
pub struct ImperialGuardianEnterResult<'a>(&'a [u8]);

impl<'a> ImperialGuardianEnterResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF7, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn day(&self) -> u8 { byte(self.0, 5) }
    pub fn zone(&self) -> u8 { byte(self.0, 6) }
    pub fn weather(&self) -> u8 { byte(self.0, 7) }
    pub fn remaining_milliseconds(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


pub mod weather_type {
    pub const SUN: u8 = 0;
    pub const RAIN: u8 = 1;
    pub const FOG: u8 = 2;
    pub const STORM: u8 = 3;
}

/// Every second during the imperial guardian event.
#[derive(Clone, Copy)]
pub struct ImperialGuardianTimer<'a>(&'a [u8]);

impl<'a> ImperialGuardianTimer<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF7, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 4) }
    pub fn remaining_milliseconds(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn monster_count(&self) -> u8 { byte(self.0, 12) }
}


pub mod timer_type {
    pub const LOOT_TIME: u8 = 0;
    pub const STANDBY: u8 = 1;
    pub const TIME_ATTACK: u8 = 2;
}

/// A zone of the imperial guardian event has been cleared, or the event ended.
#[derive(Clone, Copy)]
pub struct ImperialGuardianResult<'a>(&'a [u8]);

impl<'a> ImperialGuardianResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF7, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn experience(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// The player requested the cash shop point information (CashShopPointInfoRequest).
#[derive(Clone, Copy)]
pub struct CashShopPointInfo<'a>(&'a [u8]);

impl<'a> CashShopPointInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 45 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn view_type(&self) -> u8 { byte(self.0, 4) }
    pub fn total_cash(&self) -> f64 { f64::from_le_bytes(trozo(self.0, 5)) }
    pub fn w_coin_c(&self) -> f64 { f64::from_le_bytes(trozo(self.0, 13)) }
    pub fn w_coin_p(&self) -> f64 { f64::from_le_bytes(trozo(self.0, 21)) }
    pub fn total_points(&self) -> f64 { f64::from_le_bytes(trozo(self.0, 29)) }
    pub fn goblin_points(&self) -> f64 { f64::from_le_bytes(trozo(self.0, 37)) }
}


/// The player requested to open the cash shop dialog (CashShopOpenState).
#[derive(Clone, Copy)]
pub struct CashShopOpenStateResponse<'a>(&'a [u8]);

impl<'a> CashShopOpenStateResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn is_allowed(&self) -> bool { bits(self.0, 4, 1, 0) == 1 }
}


/// The player requested to buy an item in the cash shop (CashShopItemBuyRequest).
#[derive(Clone, Copy)]
pub struct CashShopItemBuyResult<'a>(&'a [u8]);

impl<'a> CashShopItemBuyResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 9 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn left_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 5)) }
}


pub mod cash_shop_buy_result {
    pub const SUCCESS: u8 = 0;
    pub const NOT_ENOUGH_COINS: u8 = 1;
    pub const STORAGE_FULL: u8 = 2;
    pub const SOLD_OUT: u8 = 3;
    pub const NOT_AVAILABLE_CURRENTLY: u8 = 4;
    pub const NO_LONGER_AVAILABLE: u8 = 5;
    pub const CANNOT_BE_BOUGHT: u8 = 6;
    pub const EVENT_ITEM_CANNOT_BE_BOUGHT: u8 = 7;
    pub const EVENT_ITEM_LIMIT_EXCEEDED: u8 = 8;
    pub const WRONG_COIN_TYPE: u8 = 9;
    pub const DATABASE_ACCESS_FAILED: u8 = 254;
    pub const DATABASE_ERROR: u8 = 255;
}

/// The player requested to send an item of the cash shop as gift (CashShopItemGiftRequest).
#[derive(Clone, Copy)]
pub struct CashShopItemGiftResult<'a>(&'a [u8]);

impl<'a> CashShopItemGiftResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 17 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn left_count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 5)) }
    pub fn limited_cash(&self) -> f64 { f64::from_le_bytes(trozo(self.0, 9)) }
}


pub mod cash_shop_gift_result {
    pub const SUCCESS: u8 = 0;
    pub const NOT_ENOUGH_COINS: u8 = 1;
    pub const RECIPIENT_STORAGE_FULL: u8 = 2;
    pub const RECIPIENT_NOT_FOUND: u8 = 3;
    pub const SOLD_OUT: u8 = 4;
    pub const NO_LONGER_AVAILABLE: u8 = 5;
    pub const NO_LONGER_AVAILABLE2: u8 = 6;
    pub const CANNOT_BE_GIFTED: u8 = 7;
    pub const EVENT_ITEM_CANNOT_BE_GIFTED: u8 = 8;
    pub const EVENT_ITEM_GIFT_LIMIT_EXCEEDED: u8 = 9;
    pub const WRONG_COIN_TYPE: u8 = 10;
    pub const ID_DOES_NOT_EXIST: u8 = 20;
    pub const DATABASE_ACCESS_FAILED: u8 = 254;
    pub const DATABASE_ERROR: u8 = 255;
}

/// The player requested to use an item of the cash shop storage (CashShopStorageItemConsumeRequest).
#[derive(Clone, Copy)]
pub struct CashShopStorageItemConsumeResult<'a>(&'a [u8]);

impl<'a> CashShopStorageItemConsumeResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x0B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


pub mod cash_shop_consume_result {
    pub const SUCCESS: u8 = 0;
    pub const ITEM_NOT_FOUND: u8 = 1;
    pub const PC_CAFE_ONLY: u8 = 2;
    pub const COLOR_PLAN_ACTIVE: u8 = 3;
    pub const PERSONAL_FIXED_PLAN_ACTIVE: u8 = 4;
    pub const INVENTORY_FULL: u8 = 21;
    pub const CANNOT_USE: u8 = 22;
    pub const CONFLICTING_ITEM_ACTIVE: u8 = 24;
    pub const DATABASE_ACCESS_FAILED: u8 = 254;
    pub const ERROR: u8 = 255;
}

/// The player requested a page of the cash shop storage or gift storage (CashShopStorageListRequest).
#[derive(Clone, Copy)]
pub struct CashShopStorageListResponse<'a>(&'a [u8]);

impl<'a> CashShopStorageListResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn total_item_count(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn page_item_count(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn page_index(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn total_pages(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 10)) }
}


/// The player entered the game.
#[derive(Clone, Copy)]
pub struct CashShopScriptVersion<'a>(&'a [u8]);

impl<'a> CashShopScriptVersion<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x0C));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn sale_zone(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn year(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn year_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
}


/// After CashShopStorageListResponse of the normal storage, for each item of the requested page.
#[derive(Clone, Copy)]
pub struct CashShopStorageItem<'a>(&'a [u8]);

impl<'a> CashShopStorageItem<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x0D));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 33 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn storage_index(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn item_sequence(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn storage_group_code(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn product_sequence(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn price_sequence(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
    pub fn cash_points(&self) -> f64 { f64::from_le_bytes(trozo(self.0, 24)) }
    pub fn item_type(&self) -> u8 { byte(self.0, 32) }
}


pub mod cash_shop_storage_item_type {
    pub const CASH: u8 = 67;
    pub const PRODUCT: u8 = 80;
}

/// After CashShopStorageListResponse of the gift storage, for each item of the requested page.
#[derive(Clone, Copy)]
pub struct CashShopGiftStorageItem<'a>(&'a [u8]);

impl<'a> CashShopGiftStorageItem<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x0E));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 244 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn storage_index(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn item_sequence(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn storage_group_code(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 12)) }
    pub fn product_sequence(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 16)) }
    pub fn price_sequence(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 20)) }
    pub fn cash_points(&self) -> f64 { f64::from_le_bytes(trozo(self.0, 24)) }
    pub fn item_type(&self) -> u8 { byte(self.0, 32) }
    pub fn sender_name(&self) -> String { texto(self.0, 33, 11) }
    pub fn message(&self) -> String { texto(self.0, 44, 200) }
}


/// The player entered the game.
#[derive(Clone, Copy)]
pub struct CashShopBannerVersion<'a>(&'a [u8]);

impl<'a> CashShopBannerVersion<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x15));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn sale_zone(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn year(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn year_id(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
}


/// The server requests a checksum of the client executable.
#[derive(Clone, Copy)]
pub struct ChecksumRequest<'a>(&'a [u8]);

impl<'a> ChecksumRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x03, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn key(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
}


/// After a whisper message could not be delivered.
#[derive(Clone, Copy)]
pub struct WhisperResult<'a>(&'a [u8]);

impl<'a> WhisperResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x0C, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn success(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
}


/// After a player used a skill which hits several targets at a position.
#[derive(Clone, Copy)]
pub struct SkillTargetsAnimation<'a>(&'a [u8]);

impl<'a> SkillTargetsAnimation<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x1A, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn skill_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 5)) }
    pub fn position_x(&self) -> u8 { byte(self.0, 7) }
    pub fn position_y(&self) -> u8 { byte(self.0, 8) }
    pub fn target_count(&self) -> u8 { byte(self.0, 9) }
    pub fn targets(&self) -> impl Iterator<Item = SkillTargetsAnimationSkillTarget<'a>> + use<'a> { parte(self.0, 10, usize::MAX).as_chunks::<2>().0.iter().take(usize::from(self.target_count())).map(|e| SkillTargetsAnimationSkillTarget(e)) }
}

/// Un elemento de [`SkillTargetsAnimation`].
#[derive(Clone, Copy)]
pub struct SkillTargetsAnimationSkillTarget<'a>(&'a [u8]);

impl<'a> SkillTargetsAnimationSkillTarget<'a> {
    pub fn target_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 0)) }
}


/// Unidentified notification; the client only evaluates one flag.
#[derive(Clone, Copy)]
pub struct Notification2B<'a>(&'a [u8]);

impl<'a> Notification2B<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x2B, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn flag(&self) -> bool { bits(self.0, 3, 1, 0) == 1 }
}


/// After the player repaired an item.
#[derive(Clone, Copy)]
pub struct ItemRepairResponse<'a>(&'a [u8]);

impl<'a> ItemRepairResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x34, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn money(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// After a player changed the title of his personal store.
#[derive(Clone, Copy)]
pub struct PlayerShopTitleChanged<'a>(&'a [u8]);

impl<'a> PlayerShopTitleChanged<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x3F, Some(0x10));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 52 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn shop_title(&self) -> String { texto(self.0, 6, 36) }
    pub fn player_name(&self) -> String { texto(self.0, 42, 10) }
}


/// After a party request could not be fulfilled or a party action finished.
#[derive(Clone, Copy)]
pub struct PartyRequestResult<'a>(&'a [u8]);

impl<'a> PartyRequestResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x41, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


/// After a party member picked up an item.
#[derive(Clone, Copy)]
pub struct PartyMemberItemPickedUp<'a>(&'a [u8]);

impl<'a> PartyMemberItemPickedUp<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x47, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 13 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn item_info(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
    pub fn item_level(&self) -> u8 { byte(self.0, 12) }
}


/// After players of a guild union came into view or the union relationship changed.
#[derive(Clone, Copy)]
pub struct GuildUnionViewportInfo<'a>(&'a [u8]);

impl<'a> GuildUnionViewportInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x67, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_count(&self) -> u8 { byte(self.0, 4) }
    pub fn players(&self) -> impl Iterator<Item = GuildUnionViewportInfoUnionPlayerInfo<'a>> + use<'a> { parte(self.0, 5, usize::MAX).as_chunks::<20>().0.iter().take(usize::from(self.player_count())).map(|e| GuildUnionViewportInfoUnionPlayerInfo(e)) }
}

/// Un elemento de [`GuildUnionViewportInfo`].
#[derive(Clone, Copy)]
pub struct GuildUnionViewportInfoUnionPlayerInfo<'a>(&'a [u8]);

impl<'a> GuildUnionViewportInfoUnionPlayerInfo<'a> {
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 0)) }
    pub fn guild_id(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
    pub fn relationship(&self) -> u8 { byte(self.0, 8) }
    pub fn union_name(&self) -> String { texto(self.0, 9, 8) }
}


/// The server sends preview objects (e.g. players or monsters of an event map) to be shown.
#[derive(Clone, Copy)]
pub struct ViewportPreviewObjects<'a>(&'a [u8]);

impl<'a> ViewportPreviewObjects<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x68, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn object_count(&self) -> u8 { byte(self.0, 4) }
    pub fn objects(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// The server checks if the client is still responsive.
#[derive(Clone, Copy)]
pub struct PingRequest<'a>(&'a [u8]);

impl<'a> PingRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x71, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 3 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// The server sends an authentication query of the anti cheat system (nProtect GameGuard).
#[derive(Clone, Copy)]
pub struct GameGuardAuthRequest<'a>(&'a [u8]);

impl<'a> GameGuardAuthRequest<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x73, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn data(&self) -> &'a [u8] { parte(self.0, 4, usize::MAX) }
}


/// After entering the game, the server sends the key for the map move (warp) command.
#[derive(Clone, Copy)]
pub struct MapMoveChecksumKey<'a>(&'a [u8]);

impl<'a> MapMoveChecksumKey<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x8E, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn key(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// After a warp command request.
#[derive(Clone, Copy)]
pub struct MapMoveResponse<'a>(&'a [u8]);

impl<'a> MapMoveResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x8E, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After event chips were registered.
#[derive(Clone, Copy)]
pub struct EventChipCount<'a>(&'a [u8]);

impl<'a> EventChipCount<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x95, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// The server sends the lottery (muto) numbers of the Lena event.
#[derive(Clone, Copy)]
pub struct MutoNumbers<'a>(&'a [u8]);

impl<'a> MutoNumbers<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x96, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 10 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn number1(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
    pub fn number2(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn number3(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
}


/// After a server immigration (transfer) request.
#[derive(Clone, Copy)]
pub struct ServerImmigrationResponse<'a>(&'a [u8]);

impl<'a> ServerImmigrationResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x99, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 3) }
}


/// After a player gained experience which does not fit into 16 bits.
#[derive(Clone, Copy)]
pub struct ExperienceGainedLarge<'a>(&'a [u8]);

impl<'a> ExperienceGainedLarge<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x9C, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn killed_object_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 3)) }
    pub fn added_experience_high(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn added_experience_low(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 8)) }
    pub fn damage_of_last_hit(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 10)) }
}


/// The server wants the client to play a sound effect.
#[derive(Clone, Copy)]
pub struct PlaySoundEffect<'a>(&'a [u8]);

impl<'a> PlaySoundEffect<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x9E, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn effect_number(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
}


/// After the player requested the remaining entry count of a mini game event.
#[derive(Clone, Copy)]
pub struct MiniGameEventCount<'a>(&'a [u8]);

impl<'a> MiniGameEventCount<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x9F, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn event_type(&self) -> u8 { byte(self.0, 3) }
    pub fn remaining_enter_count(&self) -> u8 { byte(self.0, 4) }
}


/// After the player requested to leave a duel channel as spectator.
#[derive(Clone, Copy)]
pub struct DuelChannelQuitResult<'a>(&'a [u8]);

impl<'a> DuelChannelQuitResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xAA, Some(0x09));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// When the player has to change to another game server, e.g. for a map which is hosted on another server.
#[derive(Clone, Copy)]
pub struct MapServerChangeInfo<'a>(&'a [u8]);

impl<'a> MapServerChangeInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB1, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 40 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn ip_address(&self) -> String { texto(self.0, 4, 16) }
    pub fn port(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 20)) }
    pub fn server_group(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 22)) }
    pub fn authentication_code1(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 24)) }
    pub fn authentication_code2(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 28)) }
    pub fn authentication_code3(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 32)) }
    pub fn authentication_code4(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 36)) }
}


/// After the authentication at the new game server.
#[derive(Clone, Copy)]
pub struct MapServerChangeResult<'a>(&'a [u8]);

impl<'a> MapServerChangeResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB1, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After the kill count of the character changed.
#[derive(Clone, Copy)]
pub struct KillCountUpdate<'a>(&'a [u8]);

impl<'a> KillCountUpdate<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xB8, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn kill_count(&self) -> u8 { byte(self.0, 4) }
}


/// After the player requested to combine jewels at Lahap.
#[derive(Clone, Copy)]
pub struct LahapJewelMixResult<'a>(&'a [u8]);

impl<'a> LahapJewelMixResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBC, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// After the player requested to split a jewel bundle at Lahap.
#[derive(Clone, Copy)]
pub struct LahapJewelUnmixResult<'a>(&'a [u8]);

impl<'a> LahapJewelUnmixResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBC, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// After the player requested the count of registered lucky coins.
#[derive(Clone, Copy)]
pub struct LuckyCoinCount<'a>(&'a [u8]);

impl<'a> LuckyCoinCount<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0B));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 4)) }
}


/// After the player registered a lucky coin.
#[derive(Clone, Copy)]
pub struct LuckyCoinRegistrationResult<'a>(&'a [u8]);

impl<'a> LuckyCoinRegistrationResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0C));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn count(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// After the player requested to exchange lucky coins.
#[derive(Clone, Copy)]
pub struct LuckyCoinExchangeResult<'a>(&'a [u8]);

impl<'a> LuckyCoinExchangeResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x0D));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// After the player requested to (un)equip an item which is used inside the inventory (BF 20).
#[derive(Clone, Copy)]
pub struct InventoryItemEquipResult<'a>(&'a [u8]);

impl<'a> InventoryItemEquipResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xBF, Some(0x20));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn inventory_slot(&self) -> u8 { byte(self.0, 4) }
    pub fn result(&self) -> u8 { byte(self.0, 5) }
}


/// During the kanturu event.
#[derive(Clone, Copy)]
pub struct KanturuRefineryState<'a>(&'a [u8]);

impl<'a> KanturuRefineryState<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD1, Some(0x02));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn state(&self) -> u8 { byte(self.0, 4) }
    pub fn detail_state(&self) -> u8 { byte(self.0, 5) }
}


/// After a cash gift was sent.
#[derive(Clone, Copy)]
pub struct CashShopSendCashGiftResult<'a>(&'a [u8]);

impl<'a> CashShopSendCashGiftResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x07));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After a cash shop buy check.
#[derive(Clone, Copy)]
pub struct CashShopBuyPossibilityResult<'a>(&'a [u8]);

impl<'a> CashShopBuyPossibilityResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x08));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After a request of the remaining count of a limited item.
#[derive(Clone, Copy)]
pub struct CashShopItemLeftCount<'a>(&'a [u8]);

impl<'a> CashShopItemLeftCount<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x09));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// Before the list of period (time limited) items.
#[derive(Clone, Copy)]
pub struct PeriodItemListCount<'a>(&'a [u8]);

impl<'a> PeriodItemListCount<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x11));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// For each period (time limited) item of the character.
#[derive(Clone, Copy)]
pub struct PeriodItemInfo<'a>(&'a [u8]);

impl<'a> PeriodItemInfo<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x12));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn item_slot(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 6)) }
    pub fn expiration_date(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// After the player requested the event item list.
#[derive(Clone, Copy)]
pub struct CashShopEventItemListCount<'a>(&'a [u8]);

impl<'a> CashShopEventItemListCount<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x13));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn count(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 4)) }
}


/// For the event item list of the cash shop.
#[derive(Clone, Copy)]
pub struct CashShopEventItemList<'a>(&'a [u8]);

impl<'a> CashShopEventItemList<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xD2, Some(0x14));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After a guild master requested to assign a role (e.g. battle master) to a guild member.
#[derive(Clone, Copy)]
pub struct GuildRoleAssignResponse<'a>(&'a [u8]);

impl<'a> GuildRoleAssignResponse<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xE1, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 3) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// After the player requested the security question of the account.
#[derive(Clone, Copy)]
pub struct AccountPasswordQuestion<'a>(&'a [u8]);

impl<'a> AccountPasswordQuestion<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF1, Some(0x03));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 35 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn question(&self) -> String { texto(self.0, 5, 30) }
}


/// After the player answered the security question of the account.
#[derive(Clone, Copy)]
pub struct AccountPasswordAnswerResult<'a>(&'a [u8]);

impl<'a> AccountPasswordAnswerResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF1, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 25 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn text(&self) -> String { texto(self.0, 5, 20) }
}


/// After the player requested to change the account password.
#[derive(Clone, Copy)]
pub struct AccountPasswordChangeResult<'a>(&'a [u8]);

impl<'a> AccountPasswordChangeResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF1, Some(0x05));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// Answer to the client packet C1 F1 06 which is sent from the game server channel message box. Purpose not fully identified.
#[derive(Clone, Copy)]
pub struct GameServerChannelResult<'a>(&'a [u8]);

impl<'a> GameServerChannelResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF1, Some(0x06));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 6 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
    pub fn value(&self) -> u8 { byte(self.0, 5) }
}


/// After the equipment of a player in the viewport changed.
#[derive(Clone, Copy)]
pub struct PlayerEquipment<'a>(&'a [u8]);

impl<'a> PlayerEquipment<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x13));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 24 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn player_id(&self) -> u16 { u16::from_be_bytes(trozo(self.0, 4)) }
    pub fn appearance(&self) -> &'a [u8] { parte(self.0, 6, 18) }
}


/// After the player requested to rename a character.
#[derive(Clone, Copy)]
pub struct CharacterRenameResult<'a>(&'a [u8]);

impl<'a> CharacterRenameResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x16));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 25 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn old_name(&self) -> String { texto(self.0, 4, 10) }
    pub fn new_name(&self) -> String { texto(self.0, 14, 10) }
    pub fn result(&self) -> u8 { byte(self.0, 24) }
}


/// After a battle soccer match ended.
#[derive(Clone, Copy)]
pub struct SoccerMatchResult<'a>(&'a [u8]);

impl<'a> SoccerMatchResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x24));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 30 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn type_(&self) -> u8 { byte(self.0, 4) }
    pub fn team1_name(&self) -> String { texto(self.0, 5, 10) }
    pub fn team1_score(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 16)) }
    pub fn team2_name(&self) -> String { texto(self.0, 18, 10) }
    pub fn team2_score(&self) -> u16 { u16::from_le_bytes(trozo(self.0, 28)) }
}


/// After a goal in battle soccer.
#[derive(Clone, Copy)]
pub struct SoccerGoal<'a>(&'a [u8]);

impl<'a> SoccerGoal<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF3, Some(0x25));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


/// After a quest request was limited by an event condition.
#[derive(Clone, Copy)]
pub struct QuestEventLimitResult<'a>(&'a [u8]);

impl<'a> QuestEventLimitResult<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn result(&self) -> u8 { byte(self.0, 4) }
}


/// After the player used an item which starts a quest.
#[derive(Clone, Copy)]
pub struct QuestStartedByItem<'a>(&'a [u8]);

impl<'a> QuestStartedByItem<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x04));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 12 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn quest_index(&self) -> u32 { u32::from_le_bytes(trozo(self.0, 8)) }
}


/// Before the active quest list.
#[derive(Clone, Copy)]
pub struct ActiveQuestListReady<'a>(&'a [u8]);

impl<'a> ActiveQuestListReady<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0xF6, Some(0x20));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 4 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
}


}

pub mod chat {
use super::super::campos::*;

/// This packet is sent by the client after it connected to the server, to authenticate itself.
pub fn authenticate(room_id: u16, token: &[u8; 10]) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x00, None, 16);
    poner(&mut p, 4, &room_id.to_le_bytes());
    poner(&mut p, 6, token);
    cerrar(p)
}

/// This packet is sent by the server after another chat client joined the chat room.
#[derive(Clone, Copy)]
pub struct ChatRoomClientJoined<'a>(&'a [u8]);

impl<'a> ChatRoomClientJoined<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x01, Some(0x00));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn client_index(&self) -> u8 { byte(self.0, 4) }
    pub fn name(&self) -> String { texto(self.0, 5, 10) }
}


/// This packet is sent by the client when it leaves the chat room, before the connection closes.
pub fn leave_chat_room() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x01, None, 3);
    cerrar(p)
}

/// This packet is sent by the server after a chat client left the chat room.
#[derive(Clone, Copy)]
pub struct ChatRoomClientLeft<'a>(&'a [u8]);

impl<'a> ChatRoomClientLeft<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x01, Some(0x01));
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 15 && codigo(p, true) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn client_index(&self) -> u8 { byte(self.0, 4) }
    pub fn name(&self) -> String { texto(self.0, 5, 10) }
}


/// This packet is sent by the server after another chat client sent a message to the current chat room.
#[derive(Clone, Copy)]
pub struct ChatRoomClients<'a>(&'a [u8]);

impl<'a> ChatRoomClients<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x02, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 8 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn client_count(&self) -> u8 { byte(self.0, 6) }
    pub fn clients(&self) -> impl Iterator<Item = ChatRoomClientsChatClient<'a>> + use<'a> { parte(self.0, 8, usize::MAX).as_chunks::<11>().0.iter().take(usize::from(self.client_count())).map(|e| ChatRoomClientsChatClient(e)) }
}

/// Un elemento de [`ChatRoomClients`].
#[derive(Clone, Copy)]
pub struct ChatRoomClientsChatClient<'a>(&'a [u8]);

impl<'a> ChatRoomClientsChatClient<'a> {
    pub fn index(&self) -> u8 { byte(self.0, 0) }
    pub fn name(&self) -> String { texto(self.0, 1, 10) }
}


/// This packet is sent by the server after another chat client sent a message to the current chat room.
#[derive(Clone, Copy)]
pub struct ChatMessage<'a>(&'a [u8]);

impl<'a> ChatMessage<'a> {
    pub const CODIGO: (u8, Option<u8>) = (0x04, None);
    /// `None` si es otro mensaje o si esta cortado.
    pub fn leer(p: &'a [u8]) -> Option<Self> { (p.len() >= 5 && codigo(p, false) == Some(Self::CODIGO)).then_some(Self(p)) }
    pub fn sender_index(&self) -> u8 { byte(self.0, 3) }
    pub fn message_length(&self) -> u8 { byte(self.0, 4) }
    pub fn message(&self) -> &'a [u8] { parte(self.0, 5, usize::MAX) }
}


/// This packet is sent by the server after another chat client sent a message to the current chat room.
pub fn chat_message(sender_index: u8, message_length: u8, message: &[u8]) -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x04, None, 5);
    poner(&mut p, 3, &[sender_index]);
    poner(&mut p, 4, &[message_length]);
    p.extend_from_slice(message);
    cerrar(p)
}

/// This packet is sent by the client in a fixed interval.
pub fn keep_alive() -> Vec<u8> {
    let mut p = cabecera(0xC1, 0x05, None, 3);
    cerrar(p)
}

}

/// Valores comunes a las dos direcciones.
pub mod comun {
pub mod item_storage_kind {
    pub const INVENTORY: u8 = 0;
    pub const TRADE: u8 = 1;
    pub const VAULT: u8 = 2;
    pub const CHAOS_MACHINE: u8 = 3;
    pub const PLAYER_SHOP: u8 = 4;
    pub const PET_TRAINER: u8 = 5;
    pub const REFINERY: u8 = 6;
    pub const SMELTING: u8 = 7;
    pub const ITEM_RESTORE: u8 = 8;
    pub const CHAOS_CARD_MASTER: u8 = 9;
    pub const CHERRY_BLOSSOM_SPIRIT: u8 = 10;
    pub const SEED_CRAFTING: u8 = 11;
    pub const SEED_SPHERE_CRAFTING: u8 = 12;
    pub const SEED_MOUNT_CRAFTING: u8 = 13;
    pub const SEED_UNMOUNT_CRAFTING: u8 = 14;
    pub const LUCKY_ITEM_TRADE: u8 = 15;
    pub const LUCKY_ITEM_REFINERY: u8 = 16;
}

pub mod legacy_quest_state {
    pub const UNDEFINED: u8 = 0;
    pub const ACTIVE: u8 = 1;
    pub const COMPLETE: u8 = 2;
    pub const INACTIVE: u8 = 3;
}

pub mod character_class_number {
    pub const DARK_WIZARD: u8 = 0;
    pub const SOUL_MASTER: u8 = 2;
    pub const GRAND_MASTER: u8 = 3;
    pub const DARK_KNIGHT: u8 = 4;
    pub const BLADE_KNIGHT: u8 = 6;
    pub const BLADE_MASTER: u8 = 7;
    pub const FAIRY_ELF: u8 = 8;
    pub const MUSE_ELF: u8 = 10;
    pub const HIGH_ELF: u8 = 11;
    pub const MAGIC_GLADIATOR: u8 = 12;
    pub const DUEL_MASTER: u8 = 13;
    pub const DARK_LORD: u8 = 16;
    pub const LORD_EMPEROR: u8 = 17;
    pub const SUMMONER: u8 = 20;
    pub const BLOODY_SUMMONER: u8 = 22;
    pub const DIMENSION_MASTER: u8 = 23;
    pub const RAGE_FIGHTER: u8 = 24;
    pub const FIST_MASTER: u8 = 25;
}

pub mod character_stat_attribute {
    pub const STRENGTH: u8 = 0;
    pub const AGILITY: u8 = 1;
    pub const VITALITY: u8 = 2;
    pub const ENERGY: u8 = 3;
    pub const LEADERSHIP: u8 = 4;
}

pub mod character_hero_state {
    pub const NEW: u8 = 0;
    pub const HERO: u8 = 1;
    pub const LIGHT_HERO: u8 = 2;
    pub const NORMAL: u8 = 3;
    pub const PLAYER_KILL_WARNING: u8 = 4;
    pub const PLAYER_KILLER1ST_STAGE: u8 = 5;
    pub const PLAYER_KILLER2ND_STAGE: u8 = 6;
}

pub mod log_out_type {
    pub const CLOSE_GAME: u8 = 0;
    pub const BACK_TO_CHARACTER_SELECTION: u8 = 1;
    pub const BACK_TO_SERVER_SELECTION: u8 = 2;
}

pub mod mini_game_type {
    pub const UNDEFINED: u8 = 0;
    pub const DEVIL_SQUARE: u8 = 1;
    pub const BLOOD_CASTLE: u8 = 2;
    pub const CURSED_TEMPLE: u8 = 3;
    pub const CHAOS_CASTLE: u8 = 4;
    pub const ILLUSION_TEMPLE: u8 = 5;
    pub const DOPPELGANGER: u8 = 6;
}

}
