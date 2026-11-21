//! NMS Copilot MCP tools.
//!
//! [`NmsTools`] exposes eight domain tools in a stable order and reads the
//! shared [`GalaxyModel`] for query operations. Construction and listing do
//! not start a server or watcher, mutate the model, or write cache. Recognized
//! query futures acquire a read lock when polled; coordinate conversion does
//! not read or lock the model. The server registers health and discoverability
//! tools separately.
//!
//! Success is returned as one JSON text item inside a successful
//! [`CallToolResult`]. Handler errors are direct `ErrorData::invalid_params`
//! values (`INVALID_PARAMS`, -32602), and an unknown name returns `None`.
//! Schemas describe client inputs but do not validate every direct trait call;
//! handler-specific argument getters determine how missing or wrong-typed
//! values are treated.
//!
//! # Tool roles
//!
//! * `search_planets` filters planets by biome, distance, discoverer, naming,
//!   and infested status; `from_base` changes its distance reference.
//! * `plan_route` accepts target names or a biome and supports warp range,
//!   radius, target count, algorithm, and round-trip options.
//! * `where_am_i` reports physical player location; `whats_nearby` searches
//!   around it and defaults to ten results.
//! * `show_system` and `show_base` return query-layer details for a required
//!   name; `galaxy_stats` reports aggregate model statistics.
//! * `convert_coordinates` converts one supplied format without reading the
//!   model; conversion output uses galaxy index 0.
//!
//! `search_planets` treats `infested: false` as unset. Missing and wrong-typed
//! optional values are ignored by the corresponding argument getter; unknown
//! fields are ignored. A string `targets` array takes precedence over `biome`
//! in `plan_route`; non-string array members are filtered, while an empty or
//! non-string-only array is an error. Without a target array, the handler needs
//! a valid biome. Only `nearest-neighbor` and `nn` select that algorithm; all
//! other algorithm values use TwoOpt. `plan_route` can panic in build profiles
//! with integer-overflow checks when the supplied warp range produces an
//! unrepresentable jump-count total; see
//! [execute_route].
//!
//! `where_am_i` reports the physical player address in its own reality; it
//! does not follow an active-galaxy selection. A missing player address is an
//! invalid-params error. A missing or placeholder system has unknown name and
//! zero planets, while a real unnamed system is displayed as `-`.
//! `whats_nearby` defaults to ten results. `show_system` requires a string
//! `name` and uses the selected-galaxy query; `show_base` requires a string
//! `name` and queries bases globally, case-insensitively. `galaxy_stats` covers
//! the complete model across galaxies.
//!
//! `convert_coordinates` checks string arguments in this order: `glyphs`,
//! `coords`, then `galactic_address`; a wrong-typed earlier value is skipped.
//! Glyph input accepts an optional `0x`/`0X` prefix followed by exactly twelve
//! hexadecimal digits. Galactic-address input parses as `u64`, then the core
//! address constructor masks it to 48 bits. Coordinate input uses the core
//! signal-booster parser. Conversion output uses galaxy index 0; it does not
//! validate that the address belongs to a save.
//!
//! See the [tool examples](crate::tools) for the full order, the exact
//! missing-position error, and a literal conversion result.

//! # Examples
//!
//! ```
//! use std::sync::Arc;
//! use fabryk_mcp::ToolRegistry;
//! use fabryk_mcp::model::{CallToolResult, ErrorData};
//! use nms_mcp::tools::NmsTools;
//! use nms_graph::GalaxyModel;
//! use serde_json::{json, Value};
//! use tokio::runtime::Builder;
//! use tokio::sync::RwLock;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let tools = NmsTools::new(Arc::new(RwLock::new(GalaxyModel::new())));
//! let listed_tools = tools.tools();
//! let names: Vec<&str> = listed_tools.iter().map(|tool| tool.name.as_ref()).collect();
//! assert_eq!(names, ["search_planets", "plan_route", "where_am_i",
//!     "whats_nearby", "show_system", "show_base", "convert_coordinates",
//!     "galaxy_stats"]);
//! assert!(tools.call("unknown", Value::Null).is_none());
//! let runtime = Builder::new_current_thread().build()?;
//! let missing = tools.call("where_am_i", json!({})).ok_or("missing tool")?;
//! let error = match runtime.block_on(missing) {
//!     Err(error) => error,
//!     Ok(_) => return Err("expected missing-position error".into()),
//! };
//! assert_eq!(error, ErrorData::invalid_params("Player position not available", None));
//!
//! let future = tools.call("convert_coordinates", json!({"glyphs":"0x200100000003"}))
//!     .ok_or("missing converter")?;
//! let result: CallToolResult = runtime.block_on(future)?;
//! assert_eq!(result.content.len(), 1);
//! assert_eq!(result.is_error, Some(false));
//! assert!(result.structured_content.is_none());
//! assert!(result.meta.is_none());
//! let text = result.content.first().and_then(|item| item.as_text()).ok_or("not text")?;
//! let actual: Value = serde_json::from_str(&text.text)?;
//! assert_eq!(actual, json!({
//!     "portal_glyphs_hex":"200100000003",
//!     "portal_glyphs_emoji":"😑🌅🌅🕊🌅🌅🌅🌅🌅🌅🌅🦕",
//!     "signal_booster":"0802:007F:07FF:0001",
//!     "galactic_address":"0x200100000003",
//!     "voxel_x":3,"voxel_y":0,"voxel_z":0,
//!     "solar_system_index":1,"planet_index":2,"galaxy":"Euclid"
//! }));
//! # Ok(())
//! # }
//! ```
//!
use std::sync::Arc;

use fabryk_mcp::model::{CallToolResult, Content, ErrorData, Tool};
use fabryk_mcp::{ToolRegistry, ToolResult, empty_input_schema};
use serde_json::{Value, json};
use tokio::sync::RwLock;

use crate::ActiveModel;
use crate::save_scope::SaveScopeContext;
use nms_core::address::GalacticAddress;
use nms_core::biome::Biome;
use nms_core::galaxy::Galaxy;
use nms_graph::BiomeFilter;
use nms_graph::GalaxyModel;
use nms_graph::RoutingAlgorithm;
use nms_query::display::{format_distance, hex_to_emoji};
use nms_query::find::{FindQuery, ReferencePoint, execute_find};
use nms_query::route::{RouteFrom, RouteQuery, TargetSelection, execute_route};
use nms_query::show::{ShowQuery, ShowResult, execute_show};
use nms_query::stats::{StatsQuery, execute_stats};

/// The eight NMS domain tools backed by a shared [`GalaxyModel`].
///
/// Construction stores the shared model without taking a snapshot, starting a
/// server or watcher, applying updates, or writing cache. Query calls acquire
/// a read lock when polled; `convert_coordinates` does not read the model. The
/// registry itself does not produce notifications.
///
/// Tools are listed in this order: `search_planets`, `plan_route`,
/// `where_am_i`, `whats_nearby`, `show_system`, `show_base`,
/// `convert_coordinates`, `galaxy_stats`. Health and discoverability are
/// registered separately by the server.
///
/// See the complete [module examples](crate::tools), including the
/// ordered tool list, missing-position error, and literal converter result.
///
/// # Errors
///
/// Known tools return typed invalid-params data for invalid arguments or query
/// state. Missing player position for `where_am_i` and `whats_nearby` is an
/// `INVALID_PARAMS` error. Unknown names return `None` instead of a future.
///
/// # Panics
///
/// Polling the recognized `plan_route` future can panic in build profiles with
/// integer-overflow checks when the supplied warp range produces an
/// unrepresentable jump-count total; see
/// [execute_route].
///
pub struct NmsTools {
    model: ActiveModel,
    save_scope: Option<SaveScopeContext>,
}

impl NmsTools {
    /// Create a registry over the shared model without taking a snapshot.
    ///
    pub fn new(model: Arc<RwLock<GalaxyModel>>) -> Self {
        Self {
            model: ActiveModel::new(model),
            save_scope: None,
        }
    }

    /// Create tools that capture the currently routed model for each call.
    pub fn with_active_model(model: ActiveModel) -> Self {
        Self {
            model,
            save_scope: None,
        }
    }

    /// Create tools with request-local selection over the shared save registry.
    pub fn with_active_model_and_save_scope(
        model: ActiveModel,
        save_scope: SaveScopeContext,
    ) -> Self {
        Self {
            model,
            save_scope: Some(save_scope),
        }
    }
}

impl ToolRegistry for NmsTools {
    /// List the eight domain tools in their documented order.
    fn tools(&self) -> Vec<Tool> {
        let scoped = self.save_scope.is_some();
        let mut tools = vec![
            search_planets_tool(scoped),
            plan_route_tool(scoped),
            where_am_i_tool(scoped),
            whats_nearby_tool(scoped),
            show_system_tool(scoped),
            show_base_tool(scoped),
            convert_coordinates_tool(),
            galaxy_stats_tool(scoped),
        ];
        if scoped {
            tools.push(list_saves_tool());
        }
        tools
    }

    /// Return a future for a recognized tool, or `None` for an unknown name.
    ///
    /// Query handlers read the current model when polled. Successful results
    /// contain one JSON text item; handler errors are typed invalid-params data.
    fn call(&self, name: &str, args: Value) -> Option<ToolResult> {
        let active = self.model.capture_save();
        if name == "list_saves" {
            let scope = self.save_scope.clone()?;
            return Some(Box::pin(async move {
                let value = scope
                    .list_saves(active.replica_id, active.path)
                    .await
                    .map_err(tool_error)?;
                text_result(value)
            }));
        }
        if !matches!(
            name,
            "search_planets"
                | "plan_route"
                | "where_am_i"
                | "whats_nearby"
                | "show_system"
                | "show_base"
                | "convert_coordinates"
                | "galaxy_stats"
        ) {
            return None;
        }
        if name == "convert_coordinates" && args.get("save").is_some() {
            return Some(Box::pin(async {
                Err(tool_error(
                    "save scope is not supported for convert_coordinates",
                ))
            }));
        }
        let explicit_scope = match args.get("save") {
            None => None,
            Some(Value::String(selector)) if !selector.is_empty() => Some(selector.clone()),
            Some(Value::String(_)) => {
                return Some(Box::pin(async {
                    Err(tool_error("save selector must not be empty"))
                }));
            }
            Some(_) => {
                return Some(Box::pin(async {
                    Err(tool_error("save selector must be a string"))
                }));
            }
        };
        let scope = self.save_scope.clone();
        let name = name.to_owned();
        Some(Box::pin(async move {
            let scoped = if let Some(selector) = explicit_scope {
                let scope = scope.ok_or_else(|| {
                    tool_error("save scoping is unavailable in this server configuration")
                })?;
                Some(scope.load(selector).await.map_err(tool_error)?)
            } else {
                None
            };
            let model = scoped
                .as_ref()
                .map(|scoped| Arc::clone(&scoped.model))
                .unwrap_or(active.model);
            dispatch_tool(&name, model, args).await
        }))
    }
}

async fn dispatch_tool(
    name: &str,
    model: Arc<RwLock<GalaxyModel>>,
    args: Value,
) -> Result<CallToolResult, ErrorData> {
    match name {
        "search_planets" => handle_search_planets(model, args).await,
        "plan_route" => handle_plan_route(model, args).await,
        "where_am_i" => handle_where_am_i(model, args).await,
        "whats_nearby" => handle_whats_nearby(model, args).await,
        "show_system" => handle_show_system(model, args).await,
        "show_base" => handle_show_base(model, args).await,
        "convert_coordinates" => handle_convert(model, args).await,
        "galaxy_stats" => handle_galaxy_stats(model, args).await,
        _ => Err(tool_error("unknown tool")),
    }
}

// ── Tool Definitions ────────────────────────────────────────────

fn schema(json: Value) -> Arc<serde_json::Map<String, Value>> {
    match json {
        Value::Object(map) => Arc::new(map),
        _ => unreachable!("schema must be a JSON object"),
    }
}

fn input_schema(value: Value, scoped: bool) -> Arc<serde_json::Map<String, Value>> {
    let mut value = value;
    if scoped && let Some(properties) = value.get_mut("properties").and_then(Value::as_object_mut) {
        properties.insert(
            "save".to_owned(),
            json!({
                "type": "string",
                "description": "Exact case-sensitive registered save name, alias, Profile ID, or Replica ID. Omit to use the active save."
            }),
        );
    }
    schema(value)
}

fn list_saves_tool() -> Tool {
    Tool::new(
        "list_saves",
        "List readable registered and conventional saves without changing the active selection.",
        Arc::new(empty_input_schema()),
    )
}

fn search_planets_tool(scoped: bool) -> Tool {
    Tool::new(
        "search_planets",
        "Search planets by biome, distance, discoverer, or name.",
        input_schema(
            json!({
                "type": "object",
                "properties": {
                    "biome": {
                        "type": "string",
                        "description": "Biome type (Lush, Toxic, Scorched, Radioactive, Frozen, Barren, Dead, Weird, Swamp, Lava, etc.)"
                    },
                    "within_ly": {
                        "type": "number",
                        "description": "Maximum distance in light-years from reference point"
                    },
                    "nearest": {
                        "type": "integer",
                        "description": "Return only the N nearest results"
                    },
                    "discoverer": {
                        "type": "string",
                        "description": "Filter by discoverer username (substring match)"
                    },
                    "named_only": {
                        "type": "boolean",
                        "description": "Only include named planets"
                    },
                    "from_base": {
                        "type": "string",
                        "description": "Measure distance from this base name (default: player position)"
                    },
                    "infested": {
                        "type": "boolean",
                        "description": "Only include infested planets"
                    }
                }
            }),
            scoped,
        ),
    )
}

fn plan_route_tool(scoped: bool) -> Tool {
    Tool::new(
        "plan_route",
        "Plan an optimal route through target systems.",
        input_schema(
            json!({
                "type": "object",
                "properties": {
                    "biome": {
                        "type": "string",
                        "description": "Visit all systems with this biome type"
                    },
                    "targets": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Specific system or base names to visit"
                    },
                    "from_base": {
                        "type": "string",
                        "description": "Start from this base (default: player position)"
                    },
                    "warp_range": {
                        "type": "number",
                        "description": "Maximum warp range per hop in light-years"
                    },
                    "within_ly": {
                        "type": "number",
                        "description": "Only include targets within this radius"
                    },
                    "max_targets": {
                        "type": "integer",
                        "description": "Maximum number of targets to include"
                    },
                    "algorithm": {
                        "type": "string",
                        "enum": ["2opt", "nearest-neighbor"],
                        "description": "Routing algorithm (default: 2opt)"
                    },
                    "round_trip": {
                        "type": "boolean",
                        "description": "Return to starting system after visiting all targets"
                    }
                }
            }),
            scoped,
        ),
    )
}

fn where_am_i_tool(scoped: bool) -> Tool {
    Tool::new(
        "where_am_i",
        "Get the player's current location.",
        if scoped {
            input_schema(json!({"type":"object", "properties":{}}), true)
        } else {
            Arc::new(empty_input_schema())
        },
    )
}

fn whats_nearby_tool(scoped: bool) -> Tool {
    Tool::new(
        "whats_nearby",
        "Find systems and planets near the player's current position.",
        input_schema(
            json!({
                "type": "object",
                "properties": {
                    "count": {
                        "type": "integer",
                        "description": "Number of nearby results to return (default: 10)"
                    },
                    "biome": {
                        "type": "string",
                        "description": "Filter by biome type"
                    }
                }
            }),
            scoped,
        ),
    )
}

fn show_system_tool(scoped: bool) -> Tool {
    Tool::new(
        "show_system",
        "Get detailed information about a star system.",
        input_schema(
            json!({
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "System name or hex address"
                    }
                },
                "required": ["name"]
            }),
            scoped,
        ),
    )
}

fn show_base_tool(scoped: bool) -> Tool {
    Tool::new(
        "show_base",
        "Get detailed information about a player base.",
        input_schema(
            json!({
                "type": "object",
                "properties": {
                    "name": {
                        "type": "string",
                        "description": "Base name (case-insensitive)"
                    }
                },
                "required": ["name"]
            }),
            scoped,
        ),
    )
}

fn convert_coordinates_tool() -> Tool {
    Tool::new(
        "convert_coordinates",
        "Convert between portal glyphs, signal booster coordinates, and galactic addresses.",
        schema(json!({
            "type": "object",
            "properties": {
                "glyphs": {
                    "type": "string",
                    "description": "Portal glyphs as 12 hex digits (e.g., 01717D8A4EA2)"
                },
                "coords": {
                    "type": "string",
                    "description": "Signal booster coordinates (XXXX:YYYY:ZZZZ:SSSS)"
                },
                "galactic_address": {
                    "type": "string",
                    "description": "Galactic address as hex (0x...)"
                }
            }
        })),
    )
}

fn galaxy_stats_tool(scoped: bool) -> Tool {
    Tool::new(
        "galaxy_stats",
        "Get aggregate statistics about the explored galaxy.",
        if scoped {
            input_schema(json!({"type":"object", "properties":{}}), true)
        } else {
            Arc::new(empty_input_schema())
        },
    )
}

// ── Helpers ─────────────────────────────────────────────────────

fn text_result(json: Value) -> Result<CallToolResult, ErrorData> {
    Ok(CallToolResult::success(vec![Content::text(
        serde_json::to_string_pretty(&json).unwrap_or_else(|_| json.to_string()),
    )]))
}

fn tool_error(msg: &str) -> ErrorData {
    ErrorData::invalid_params(msg.to_string(), None)
}

// ── Shared JSON builders (used by both tools and resources) ──────

/// Build JSON for the player's current location.
///
/// Returns `Err` if the player position is not available.
pub(crate) fn build_where_am_i_json(model: &GalaxyModel) -> Result<serde_json::Value, String> {
    let addr = model
        .player_position()
        .ok_or_else(|| "Player position not available".to_string())?;

    let portal_hex = format!("{:012X}", addr.packed());
    let galaxy = Galaxy::by_index(addr.reality_index);

    let id = nms_core::system::SystemId::from_address(addr);
    let (system_name, system_planets) = match model.system(&id) {
        Some(system) if !model.is_player_placeholder(&id) => {
            (system.name.as_deref().unwrap_or("-"), system.planets.len())
        }
        _ => ("(unknown)", 0),
    };

    Ok(json!({
        "system": system_name,
        "planets_in_system": system_planets,
        "galaxy": galaxy.name,
        "voxel_x": addr.voxel_x(),
        "voxel_y": addr.voxel_y(),
        "voxel_z": addr.voxel_z(),
        "solar_system_index": addr.solar_system_index(),
        "portal_glyphs_hex": portal_hex,
        "portal_glyphs_emoji": hex_to_emoji(&portal_hex),
        "signal_booster": addr.to_signal_booster(),
    }))
}

/// Build JSON for galaxy statistics.
pub(crate) fn build_galaxy_stats_json(model: &GalaxyModel) -> serde_json::Value {
    let result = execute_stats(
        model,
        &StatsQuery {
            biomes: true,
            discoveries: true,
        },
    );

    let biome_breakdown: Vec<Value> = {
        let mut biomes: Vec<_> = result.biome_counts.iter().collect();
        biomes.sort_by_key(|item| std::cmp::Reverse(*item.1));
        biomes
            .iter()
            .map(|(biome, count)| json!({ "biome": biome.to_string(), "count": count }))
            .collect()
    };

    json!({
        "systems": result.system_count,
        "planets": result.planet_count,
        "bases": result.base_count,
        "named_systems": result.named_system_count,
        "named_planets": result.named_planet_count,
        "infested_planets": result.infested_count,
        "biome_distribution": biome_breakdown,
        "unknown_biome_count": result.unknown_biome_count,
    })
}

/// Build JSON for all player bases.
pub(crate) fn build_bases_json(model: &GalaxyModel) -> serde_json::Value {
    let bases: Vec<Value> = model
        .bases
        .values()
        .map(|b| {
            let portal_hex = format!("{:012X}", b.address.packed());
            json!({
                "name": b.name,
                "type": format!("{}", b.base_type),
                "portal_glyphs_hex": portal_hex,
                "portal_glyphs_emoji": hex_to_emoji(&portal_hex),
            })
        })
        .collect();

    json!({
        "count": bases.len(),
        "bases": bases,
    })
}

// ── Tool Handlers ───────────────────────────────────────────────

async fn handle_search_planets(
    model: Arc<RwLock<GalaxyModel>>,
    args: Value,
) -> Result<CallToolResult, ErrorData> {
    let model = model.read().await;
    let biome = parse_biome_arg(&args, "biome")?;

    let reference = match args.get("from_base").and_then(|v| v.as_str()) {
        Some(name) => ReferencePoint::Base(name.into()),
        None => ReferencePoint::CurrentPosition,
    };

    let infested = args
        .get("infested")
        .and_then(|v| v.as_bool())
        .and_then(|b| b.then_some(true));

    let query = FindQuery {
        biome,
        biome_subtype: None,
        infested,
        within_ly: args.get("within_ly").and_then(|v| v.as_f64()),
        nearest: args
            .get("nearest")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize),
        discoverer: args
            .get("discoverer")
            .and_then(|v| v.as_str())
            .map(String::from),
        named_only: args
            .get("named_only")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        name_pattern: None,
        from: reference,
    };

    let results = execute_find(&model, &query).map_err(|e| tool_error(&e.to_string()))?;

    let planets: Vec<Value> = results
        .iter()
        .map(|r| {
            json!({
                "planet": r.planet.name.as_deref().unwrap_or("-"),
                "biome": r.planet.biome.map(|b| b.to_string()),
                "infested": r.planet.infested,
                "system": r.system.name.as_deref().unwrap_or("-"),
                "distance": format_distance(r.distance_ly),
                "distance_ly": r.distance_ly,
                "portal_glyphs_hex": &r.portal_hex,
                "portal_glyphs_emoji": hex_to_emoji(&r.portal_hex),
                "discoverer": r.system.discoverer.as_deref().unwrap_or("unknown"),
            })
        })
        .collect();

    text_result(json!({
        "count": planets.len(),
        "results": planets,
    }))
}

async fn handle_plan_route(
    model: Arc<RwLock<GalaxyModel>>,
    args: Value,
) -> Result<CallToolResult, ErrorData> {
    let model = model.read().await;
    let targets_arg = args.get("targets").and_then(|v| v.as_array()).map(|a| {
        a.iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect::<Vec<_>>()
    });

    let biome_arg = parse_biome_arg(&args, "biome")?;

    let targets = if let Some(names) = targets_arg {
        if names.is_empty() {
            return Err(tool_error("targets array is empty"));
        }
        TargetSelection::Named(names)
    } else if let Some(biome) = biome_arg {
        TargetSelection::Biome(BiomeFilter {
            biome: Some(biome),
            ..Default::default()
        })
    } else {
        return Err(tool_error("Specify either 'biome' or 'targets'"));
    };

    let from = match args.get("from_base").and_then(|v| v.as_str()) {
        Some(name) => RouteFrom::Base(name.into()),
        None => RouteFrom::CurrentPosition,
    };

    let algorithm = match args.get("algorithm").and_then(|v| v.as_str()) {
        Some("nearest-neighbor") | Some("nn") => RoutingAlgorithm::NearestNeighbor,
        _ => RoutingAlgorithm::TwoOpt,
    };

    let query = RouteQuery {
        targets,
        from,
        warp_range: args.get("warp_range").and_then(|v| v.as_f64()),
        within_ly: args.get("within_ly").and_then(|v| v.as_f64()),
        max_targets: args
            .get("max_targets")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize),
        algorithm,
        return_to_start: args
            .get("round_trip")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    };

    let result = execute_route(&model, &query).map_err(|e| tool_error(&e.to_string()))?;

    let hops: Vec<Value> = result
        .route
        .hops
        .iter()
        .enumerate()
        .map(|(i, hop)| {
            let sys = model.system(&hop.system_id);
            let sys_name = sys.and_then(|s| s.name.as_deref()).unwrap_or("-");
            let portal_hex = sys
                .map(|s| format!("{:012X}", s.address.packed()))
                .unwrap_or_default();

            json!({
                "hop": i + 1,
                "system": sys_name,
                "is_waypoint": hop.is_waypoint,
                "leg_distance": format_distance(hop.leg_distance_ly),
                "leg_distance_ly": hop.leg_distance_ly,
                "cumulative": format_distance(hop.cumulative_ly),
                "cumulative_ly": hop.cumulative_ly,
                "portal_glyphs_hex": portal_hex,
                "portal_glyphs_emoji": hex_to_emoji(&portal_hex),
            })
        })
        .collect();

    let algo_name = match result.algorithm {
        RoutingAlgorithm::NearestNeighbor => "nearest-neighbor",
        RoutingAlgorithm::TwoOpt => "2-opt",
    };

    text_result(json!({
        "hops": hops,
        "total_distance": format_distance(result.route.total_distance_ly),
        "total_distance_ly": result.route.total_distance_ly,
        "targets_visited": result.targets_visited,
        "algorithm": algo_name,
        "warp_range": result.warp_range,
        "warp_jumps": result.warp_jumps,
    }))
}

async fn handle_where_am_i(
    model: Arc<RwLock<GalaxyModel>>,
    _args: Value,
) -> Result<CallToolResult, ErrorData> {
    let model = model.read().await;
    let json = build_where_am_i_json(&model).map_err(|e| tool_error(&e))?;
    text_result(json)
}

async fn handle_whats_nearby(
    model: Arc<RwLock<GalaxyModel>>,
    args: Value,
) -> Result<CallToolResult, ErrorData> {
    let model = model.read().await;
    let count = args
        .get("count")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(10);

    let biome = parse_biome_arg(&args, "biome")?;

    let query = FindQuery {
        biome,
        nearest: Some(count),
        from: ReferencePoint::CurrentPosition,
        ..Default::default()
    };

    let results = execute_find(&model, &query).map_err(|e| tool_error(&e.to_string()))?;

    let nearby: Vec<Value> = results
        .iter()
        .map(|r| {
            json!({
                "planet": r.planet.name.as_deref().unwrap_or("-"),
                "biome": r.planet.biome.map(|b| b.to_string()),
                "system": r.system.name.as_deref().unwrap_or("-"),
                "distance": format_distance(r.distance_ly),
                "distance_ly": r.distance_ly,
                "portal_glyphs_emoji": hex_to_emoji(&r.portal_hex),
            })
        })
        .collect();

    text_result(json!({
        "count": nearby.len(),
        "from": "player position",
        "results": nearby,
    }))
}

async fn handle_show_system(
    model: Arc<RwLock<GalaxyModel>>,
    args: Value,
) -> Result<CallToolResult, ErrorData> {
    let model = model.read().await;
    let name = args
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| tool_error("'name' is required"))?;

    let result = execute_show(&model, &ShowQuery::System(name.into()))
        .map_err(|e| tool_error(&e.to_string()))?;

    match result {
        ShowResult::System(s) => {
            let planets: Vec<Value> = s
                .system
                .planets
                .iter()
                .map(|p| {
                    json!({
                        "index": p.index,
                        "name": p.name.as_deref().unwrap_or("-"),
                        "biome": p.biome.map(|b| b.to_string()),
                        "infested": p.infested,
                    })
                })
                .collect();

            text_result(json!({
                "name": s.system.name.as_deref().unwrap_or("-"),
                "galaxy": s.galaxy_name,
                "discoverer": s.system.discoverer.as_deref().unwrap_or("unknown"),
                "portal_glyphs_hex": s.portal_hex,
                "portal_glyphs_emoji": hex_to_emoji(&s.portal_hex),
                "distance_from_player": s.distance_from_player.map(format_distance),
                "voxel_x": s.system.address.voxel_x(),
                "voxel_y": s.system.address.voxel_y(),
                "voxel_z": s.system.address.voxel_z(),
                "planets": planets,
            }))
        }
        ShowResult::Base(_) => Err(tool_error("unexpected result type")),
    }
}

async fn handle_show_base(
    model: Arc<RwLock<GalaxyModel>>,
    args: Value,
) -> Result<CallToolResult, ErrorData> {
    let model = model.read().await;
    let name = args
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| tool_error("'name' is required"))?;

    let result = execute_show(&model, &ShowQuery::Base(name.into()))
        .map_err(|e| tool_error(&e.to_string()))?;

    match result {
        ShowResult::Base(b) => text_result(json!({
            "name": b.base.name,
            "type": format!("{}", b.base.base_type),
            "galaxy": b.galaxy_name,
            "portal_glyphs_hex": b.portal_hex,
            "portal_glyphs_emoji": hex_to_emoji(&b.portal_hex),
            "distance_from_player": b.distance_from_player.map(format_distance),
            "system": b.system.as_ref().and_then(|s| s.name.as_deref()),
            "system_planet_count": b.system.as_ref().map(|s| s.planets.len()),
        })),
        ShowResult::System(_) => Err(tool_error("unexpected result type")),
    }
}

async fn handle_convert(
    _model: Arc<RwLock<GalaxyModel>>,
    args: Value,
) -> Result<CallToolResult, ErrorData> {
    let addr = if let Some(glyphs) = args.get("glyphs").and_then(|v| v.as_str()) {
        let hex = glyphs
            .strip_prefix("0x")
            .or_else(|| glyphs.strip_prefix("0X"))
            .unwrap_or(glyphs);
        if hex.len() != 12 {
            return Err(tool_error(&format!(
                "Portal glyphs must be 12 hex digits, got {}",
                hex.len()
            )));
        }
        let packed =
            u64::from_str_radix(hex, 16).map_err(|_| tool_error(&format!("Invalid hex: {hex}")))?;
        GalacticAddress::from_packed(packed, 0)
    } else if let Some(coords) = args.get("coords").and_then(|v| v.as_str()) {
        GalacticAddress::from_signal_booster(coords, 0, 0)
            .map_err(|e| tool_error(&format!("Invalid coordinates: {e}")))?
    } else if let Some(ga) = args.get("galactic_address").and_then(|v| v.as_str()) {
        let hex = ga
            .strip_prefix("0x")
            .or_else(|| ga.strip_prefix("0X"))
            .unwrap_or(ga);
        let packed = u64::from_str_radix(hex, 16)
            .map_err(|_| tool_error(&format!("Invalid galactic address: {ga}")))?;
        GalacticAddress::from_packed(packed, 0)
    } else {
        return Err(tool_error(
            "Specify 'glyphs', 'coords', or 'galactic_address'",
        ));
    };

    let portal_hex = format!("{:012X}", addr.packed());
    let galaxy = Galaxy::by_index(addr.reality_index);

    text_result(json!({
        "portal_glyphs_hex": portal_hex,
        "portal_glyphs_emoji": hex_to_emoji(&portal_hex),
        "signal_booster": addr.to_signal_booster(),
        "galactic_address": format!("0x{:012X}", addr.packed()),
        "voxel_x": addr.voxel_x(),
        "voxel_y": addr.voxel_y(),
        "voxel_z": addr.voxel_z(),
        "solar_system_index": addr.solar_system_index(),
        "planet_index": addr.planet_index(),
        "galaxy": galaxy.name,
    }))
}

async fn handle_galaxy_stats(
    model: Arc<RwLock<GalaxyModel>>,
    _args: Value,
) -> Result<CallToolResult, ErrorData> {
    let model = model.read().await;
    text_result(build_galaxy_stats_json(&model))
}

fn parse_biome_arg(args: &Value, key: &str) -> Result<Option<Biome>, ErrorData> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| {
            s.parse::<Biome>()
                .map_err(|e| tool_error(&format!("Invalid biome: {e}")))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nms_graph::GalaxyModel;
    use tokio::sync::RwLock;

    fn test_model() -> Arc<RwLock<GalaxyModel>> {
        let json = r#"{
            "Version": 4720, "Platform": "Mac|Final", "ActiveContext": "Main",
            "CommonStateData": {"SaveName": "Test", "TotalPlayTime": 100},
            "BaseContext": {
                "GameMode": 1,
                "PlayerStateData": {
                    "UniverseAddress": {"RealityIndex": 0, "GalacticAddress": {"VoxelX": 0, "VoxelY": 0, "VoxelZ": 0, "SolarSystemIndex": 1, "PlanetIndex": 0}},
                    "Units": 0, "Nanites": 0, "Specials": 0,
                    "PersistentPlayerBases": [{"BaseVersion": 8, "GalacticAddress": "0x001000000064", "Position": [0.0,0.0,0.0], "Forward": [1.0,0.0,0.0], "LastUpdateTimestamp": 0, "Objects": [], "RID": "", "Owner": {"LID":"","UID":"1","USN":"","PTK":"ST","TS":0}, "Name": "Alpha Base", "BaseType": {"PersistentBaseTypes": "HomePlanetBase"}, "LastEditedById": "", "LastEditedByUsername": ""}]
                }
            },
            "ExpeditionContext": {"GameMode": 6, "PlayerStateData": {"UniverseAddress": {"RealityIndex": 0, "GalacticAddress": {"VoxelX": 0, "VoxelY": 0, "VoxelZ": 0, "SolarSystemIndex": 0, "PlanetIndex": 0}}, "Units": 0, "Nanites": 0, "Specials": 0, "PersistentPlayerBases": []}},
            "DiscoveryManagerData": {"DiscoveryData-v1": {"ReserveStore": 0, "ReserveManaged": 0, "Store": {"Record": [
                {"DD": {"UA": "0x001000000064", "DT": "SolarSystem", "VP": []}, "DM": {}, "OWS": {"LID": "", "UID": "1", "USN": "Explorer", "PTK": "ST", "TS": 1700000000}, "FL": {"U": 1}},
                {"DD": {"UA": "0x101000000064", "DT": "Planet", "VP": ["0xAB", 0]}, "DM": {}, "OWS": {"LID": "", "UID": "1", "USN": "Explorer", "PTK": "ST", "TS": 1700000000}, "FL": {"U": 1}},
                {"DD": {"UA": "0x002000000C80", "DT": "SolarSystem", "VP": []}, "DM": {}, "OWS": {"LID": "", "UID": "1", "USN": "Traveler", "PTK": "ST", "TS": 1700000000}, "FL": {"U": 1}},
                {"DD": {"UA": "0x102000000C80", "DT": "Planet", "VP": ["0xCD", 1]}, "DM": {}, "OWS": {"LID": "", "UID": "1", "USN": "Traveler", "PTK": "ST", "TS": 1700000000}, "FL": {"U": 1}},
                {"DD": {"UA": "0x003000001900", "DT": "SolarSystem", "VP": []}, "DM": {}, "OWS": {"LID": "", "UID": "1", "USN": "Traveler", "PTK": "ST", "TS": 1700000000}, "FL": {"U": 1}},
                {"DD": {"UA": "0x103000001900", "DT": "Planet", "VP": ["0xAB", 0]}, "DM": {}, "OWS": {"LID": "", "UID": "1", "USN": "Traveler", "PTK": "ST", "TS": 1700000000}, "FL": {"U": 1}}
            ]}}}
        }"#;
        Arc::new(RwLock::new(
            nms_save::parse_save(json.as_bytes())
                .map(|save| GalaxyModel::from_save(&save))
                .expect("test model JSON is valid"),
        ))
    }

    #[test]
    fn test_tools_has_all_eight() {
        let tools = NmsTools::new(test_model());
        let tool_list = tools.tools();
        let names: Vec<&str> = tool_list.iter().map(|t| t.name.as_ref()).collect();
        assert_eq!(names.len(), 8);
        assert!(names.contains(&"search_planets"));
        assert!(names.contains(&"plan_route"));
        assert!(names.contains(&"where_am_i"));
        assert!(names.contains(&"whats_nearby"));
        assert!(names.contains(&"show_system"));
        assert!(names.contains(&"show_base"));
        assert!(names.contains(&"convert_coordinates"));
        assert!(names.contains(&"galaxy_stats"));
    }

    #[test]
    fn test_tools_unknown_returns_none() {
        let tools = NmsTools::new(test_model());
        assert!(tools.call("nonexistent", json!({})).is_none());
    }

    #[test]
    fn test_tools_tool_count() {
        let tools = NmsTools::new(test_model());
        assert_eq!(tools.tool_count(), 8);
    }

    #[test]
    fn test_tools_schemas_valid() {
        let tools = NmsTools::new(test_model());
        fabryk_mcp::assert_tools_valid(&tools);
    }

    #[test]
    fn test_scoped_tools_list_inventory_and_scope_model_queries() {
        let tools = NmsTools::with_active_model_and_save_scope(
            ActiveModel::new(test_model()),
            SaveScopeContext::unavailable(),
        );
        let listed = tools.tools();
        let names: Vec<_> = listed.iter().map(|tool| tool.name.as_ref()).collect();
        assert_eq!(names.last(), Some(&"list_saves"));
        assert_eq!(listed.len(), 9);
        fabryk_mcp::assert_tools_valid(&tools);
    }

    #[tokio::test]
    async fn test_scoped_tool_errors_are_safe_and_converter_rejects_scope() {
        let tools = NmsTools::with_active_model_and_save_scope(
            ActiveModel::new(test_model()),
            SaveScopeContext::unavailable(),
        );
        let result = tools
            .call("where_am_i", json!({"save":"/private/guessed/path"}))
            .expect("known tool")
            .await;
        assert_eq!(
            result.unwrap_err(),
            ErrorData::invalid_params(
                "save scoping is unavailable in this server configuration",
                None
            )
        );
        let result = tools
            .call("convert_coordinates", json!({"save":"fixture"}))
            .expect("known converter")
            .await;
        assert_eq!(
            result.unwrap_err(),
            ErrorData::invalid_params("save scope is not supported for convert_coordinates", None)
        );
    }

    #[tokio::test]
    async fn test_where_am_i_returns_position() {
        let tools = NmsTools::new(test_model());
        let result = tools.call("where_am_i", json!({})).unwrap().await;
        assert!(result.is_ok());
        let ctr = result.unwrap();
        let text = extract_text(&ctr);
        let v: Value = serde_json::from_str(&text).expect("valid JSON");
        assert!(v.get("system").is_some());
        assert!(v.get("portal_glyphs_hex").is_some());
        assert!(v.get("galaxy").is_some());
    }

    #[tokio::test]
    async fn test_where_am_i_reports_physical_galaxy_independent_of_selection() {
        use nms_core::player::PlayerState;
        use nms_core::system::{Planet, System};

        let model = test_model();
        let a0 = GalacticAddress::new(0, 0, 0, 1, 0, 0);
        let a9 = GalacticAddress::new(0, 0, 0, 1, 0, 9);
        {
            let mut guard = model.write().await;
            guard.insert_system(System::new(
                a0,
                Some("Origin-0".into()),
                None,
                None,
                vec![Planet::new(
                    0,
                    Some(Biome::Lush),
                    None,
                    false,
                    Some("Leaf-0".into()),
                    None,
                )],
            ));
            guard.insert_system(System::new(
                a9,
                Some("Destination-9".into()),
                None,
                None,
                vec![Planet::new(
                    0,
                    Some(Biome::Toxic),
                    None,
                    false,
                    Some("Leaf-9".into()),
                    None,
                )],
            ));
            guard.player_state = Some(PlayerState::new(a0, 0, None, None, 7, 8, 9));
            guard.set_active_galaxy(9);
        }
        let tools = NmsTools::new(Arc::clone(&model));

        let first = tools.call("where_am_i", json!({})).unwrap().await.unwrap();
        let first_json: Value = serde_json::from_str(&extract_text(&first)).expect("valid JSON");
        assert_eq!(first_json["system"], "Origin-0");
        assert_eq!(first_json["galaxy"], "Euclid");
        assert_eq!(first_json["planets_in_system"], 1);
        assert_eq!(first_json["voxel_x"], 0);

        {
            let mut guard = model.write().await;
            guard.apply_delta(&nms_core::SaveDelta {
                player_moved: Some(nms_core::PlayerMoved { from: a0, to: a9 }),
                ..nms_core::SaveDelta::empty()
            });
            guard.set_active_galaxy(0);
        }
        let physical_state = model.read().await.player_state.clone();
        let selected = model.read().await.active_galaxy;
        let second = tools.call("where_am_i", json!({})).unwrap().await.unwrap();
        let second_json: Value = serde_json::from_str(&extract_text(&second)).expect("valid JSON");
        assert_eq!(second_json["system"], "Destination-9");
        assert_eq!(second_json["galaxy"], "Eissentam");
        assert_eq!(second_json["planets_in_system"], 1);
        {
            let guard = model.read().await;
            assert_eq!(guard.player_state, physical_state);
            assert_eq!(guard.active_galaxy, selected);
        }
        {
            let mut guard = model.write().await;
            guard.apply_delta(&nms_core::SaveDelta {
                player_moved: Some(nms_core::delta::PlayerMoved { from: a9, to: a0 }),
                ..nms_core::SaveDelta::empty()
            });
            guard.set_active_galaxy(9);
        }
        let reverse_state = model.read().await.player_state.clone();
        let reverse_selected = model.read().await.active_galaxy;
        let reverse = tools.call("where_am_i", json!({})).unwrap().await.unwrap();
        let reverse_json: Value =
            serde_json::from_str(&extract_text(&reverse)).expect("valid JSON");
        assert_eq!(reverse_json["system"], "Origin-0");
        assert_eq!(reverse_json["galaxy"], "Euclid");
        let guard = model.read().await;
        assert_eq!(guard.player_state, reverse_state);
        assert_eq!(guard.active_galaxy, reverse_selected);
    }

    #[test]
    fn test_where_am_i_uses_exact_system_identity_and_distinguishes_empty_from_marker() {
        use nms_core::player::PlayerState;
        use nms_core::system::{Planet, System, SystemId};

        let mut model = GalaxyModel::new();
        let decoy = GalacticAddress::new(0, 0, 0, 1, 0, 0);
        let physical = GalacticAddress::new(0, 0, 0, 2, 5, 0);
        let selected_galaxy_decoy = GalacticAddress::new(0, 0, 0, 2, 0, 9);
        let decoy_id = SystemId::from_address(&decoy);
        let physical_id = SystemId::from_address(&physical);
        model.insert_system(System::new(
            decoy,
            Some("Nearby Decoy".into()),
            None,
            None,
            vec![Planet::new(0, Some(Biome::Lush), None, false, None, None)],
        ));
        model.insert_system(System::new(
            selected_galaxy_decoy,
            Some("Selected Galaxy Decoy".into()),
            None,
            None,
            vec![Planet::new(0, Some(Biome::Toxic), None, false, None, None)],
        ));
        model.player_state = Some(PlayerState::new(physical, 0, None, None, 7, 8, 9));
        model.set_active_galaxy(9);

        let snapshot = |model: &GalaxyModel| {
            let id_key = |id: &nms_graph::SystemId| (id.reality_index(), id.system_address());
            let mut graph_nodes = model.graph.node_weights().map(id_key).collect::<Vec<_>>();
            graph_nodes.sort();
            let mut graph_edges = model
                .graph
                .edge_indices()
                .map(|edge| {
                    let (left, right) = model.graph.edge_endpoints(edge).expect("edge endpoints");
                    let mut endpoints = [
                        id_key(model.graph.node_weight(left).expect("left endpoint exists")),
                        id_key(
                            model
                                .graph
                                .node_weight(right)
                                .expect("right endpoint exists"),
                        ),
                    ];
                    endpoints.sort();
                    (
                        endpoints,
                        model
                            .graph
                            .edge_weight(edge)
                            .expect("edge weight exists")
                            .to_bits(),
                    )
                })
                .collect::<Vec<_>>();
            graph_edges.sort();
            let mut spatial_rows = model
                .spatial
                .iter()
                .flat_map(|(galaxy, tree)| {
                    tree.iter().map(|point| {
                        (
                            *galaxy,
                            point.id.reality_index(),
                            point.id.system_address(),
                            point.point.map(f64::to_bits),
                        )
                    })
                })
                .collect::<Vec<_>>();
            spatial_rows.sort();
            (
                (
                    model.systems.clone(),
                    model.planets.clone(),
                    model.bases.clone(),
                ),
                (
                    model.node_map.clone(),
                    graph_nodes,
                    graph_edges,
                    spatial_rows,
                ),
                (
                    model.name_index.clone(),
                    model.biome_index.clone(),
                    model.address_to_id.clone(),
                ),
                (
                    model.player_state.clone(),
                    model.active_galaxy,
                    model
                        .systems
                        .keys()
                        .filter(|id| model.is_player_placeholder(id))
                        .copied()
                        .collect::<std::collections::HashSet<_>>(),
                ),
            )
        };
        let initial_state = snapshot(&model);

        let unknown = build_where_am_i_json(&model).unwrap();
        assert_eq!(
            unknown,
            json!({
                "system": "(unknown)",
                "planets_in_system": 0,
                "galaxy": "Euclid",
                "voxel_x": 0,
                "voxel_y": 0,
                "voxel_z": 0,
                "solar_system_index": 2,
                "portal_glyphs_hex": "500200000000",
                "portal_glyphs_emoji": hex_to_emoji("500200000000"),
                "signal_booster": "07FF:007F:07FF:0002",
            })
        );
        assert_ne!(decoy_id, physical_id);
        assert_eq!(model.system_count(), 2);
        assert_eq!(snapshot(&model), initial_state);

        model.insert_player_placeholder(physical);
        let marked_state = snapshot(&model);
        let marked = build_where_am_i_json(&model).unwrap();
        assert_eq!(
            marked,
            json!({
                "system": "(unknown)",
                "planets_in_system": 0,
                "galaxy": "Euclid",
                "voxel_x": 0,
                "voxel_y": 0,
                "voxel_z": 0,
                "solar_system_index": 2,
                "portal_glyphs_hex": "500200000000",
                "portal_glyphs_emoji": hex_to_emoji("500200000000"),
                "signal_booster": "07FF:007F:07FF:0002",
            })
        );
        assert!(model.is_player_placeholder(&physical_id));
        assert_eq!(snapshot(&model), marked_state);

        let genuine_empty = System::new(physical, None, None, None, vec![]);
        model.insert_system(genuine_empty);
        let empty_state = snapshot(&model);
        let empty = build_where_am_i_json(&model).unwrap();
        assert_eq!(
            empty,
            json!({
                "system": "-",
                "planets_in_system": 0,
                "galaxy": "Euclid",
                "voxel_x": 0,
                "voxel_y": 0,
                "voxel_z": 0,
                "solar_system_index": 2,
                "portal_glyphs_hex": "500200000000",
                "portal_glyphs_emoji": hex_to_emoji("500200000000"),
                "signal_booster": "07FF:007F:07FF:0002",
            })
        );
        assert!(!model.is_player_placeholder(&physical_id));
        assert_ne!(empty_state, marked_state);
        assert_eq!(snapshot(&model), empty_state);

        let mut promoted = GalaxyModel::new();
        promoted.player_state = Some(PlayerState::new(physical, 0, None, None, 7, 8, 9));
        promoted.insert_player_placeholder(physical);
        let unnamed_planet = Planet::new(5, Some(Biome::Toxic), None, false, None, Some(171));
        promoted.insert_system(System::new(
            GalacticAddress::from_packed(physical_id.system_address(), 0),
            None,
            Some("Explorer".into()),
            Some(
                "2023-11-14T22:13:20Z"
                    .parse()
                    .expect("literal RFC3339 timestamp"),
            ),
            vec![unnamed_planet],
        ));
        let unnamed_state = snapshot(&promoted);
        let genuine_unnamed = build_where_am_i_json(&promoted).unwrap();
        assert_eq!(
            genuine_unnamed,
            json!({
                "system": "-",
                "planets_in_system": 1,
                "galaxy": "Euclid",
                "voxel_x": 0,
                "voxel_y": 0,
                "voxel_z": 0,
                "solar_system_index": 2,
                "portal_glyphs_hex": "500200000000",
                "portal_glyphs_emoji": hex_to_emoji("500200000000"),
                "signal_booster": "07FF:007F:07FF:0002",
            })
        );
        assert!(!promoted.is_player_placeholder(&physical_id));
        assert_eq!(snapshot(&promoted), unnamed_state);

        let named_duplicate = System::new(
            GalacticAddress::from_packed(physical_id.system_address(), 0),
            Some("Exact Physical Discovery".into()),
            None,
            None,
            vec![Planet::new(
                5,
                Some(Biome::Toxic),
                None,
                false,
                Some("U2".into()),
                None,
            )],
        );
        let duplicate_state = snapshot(&promoted);
        promoted.insert_system(named_duplicate);
        assert_eq!(snapshot(&promoted), duplicate_state);
        assert_eq!(build_where_am_i_json(&promoted).unwrap(), genuine_unnamed);
        assert_eq!(snapshot(&promoted), duplicate_state);

        let mut fresh_named = GalaxyModel::new();
        fresh_named.player_state = Some(PlayerState::new(physical, 0, None, None, 7, 8, 9));
        fresh_named.set_active_galaxy(9);
        fresh_named.insert_player_placeholder(physical);
        fresh_named.insert_system(System::new(
            GalacticAddress::from_packed(physical_id.system_address(), 0),
            Some("Exact Physical Discovery".into()),
            None,
            None,
            vec![Planet::new(
                5,
                Some(Biome::Toxic),
                None,
                false,
                Some("U2".into()),
                None,
            )],
        ));
        let named_state = snapshot(&fresh_named);
        let named_location = build_where_am_i_json(&fresh_named).unwrap();
        assert_eq!(
            named_location,
            json!({
                "system": "Exact Physical Discovery",
                "planets_in_system": 1,
                "galaxy": "Euclid",
                "voxel_x": 0,
                "voxel_y": 0,
                "voxel_z": 0,
                "solar_system_index": 2,
                "portal_glyphs_hex": "500200000000",
                "portal_glyphs_emoji": hex_to_emoji("500200000000"),
                "signal_booster": "07FF:007F:07FF:0002",
            })
        );
        // The selected-galaxy same-voxel decoy remains unrelated to physical U2.
        assert_eq!(snapshot(&fresh_named), named_state);

        for physical_galaxy in [0, 9] {
            for reverse_order in [false, true] {
                for state in ["absent", "marked", "empty", "unnamed", "named", "duplicate"] {
                    let opposite_galaxy = if physical_galaxy == 0 { 9 } else { 0 };
                    let physical = GalacticAddress::new(0, 0, 0, 2, 5, physical_galaxy);
                    let physical_id = SystemId::from_address(&physical);
                    let same_voxel_other_ssi = GalacticAddress::new(0, 0, 0, 1, 0, physical_galaxy);
                    let same_ssi_other_galaxy =
                        GalacticAddress::new(0, 0, 0, 2, 0, opposite_galaxy);
                    let decoys = [
                        System::new(
                            same_voxel_other_ssi,
                            Some("Same voxel other SSI".into()),
                            None,
                            None,
                            vec![
                                Planet::new(0, Some(Biome::Lush), None, false, None, None),
                                Planet::new(1, Some(Biome::Toxic), None, false, None, None),
                            ],
                        ),
                        System::new(
                            same_ssi_other_galaxy,
                            Some("Same SSI other galaxy".into()),
                            None,
                            None,
                            vec![
                                Planet::new(0, Some(Biome::Lush), None, false, None, None),
                                Planet::new(1, Some(Biome::Toxic), None, false, None, None),
                                Planet::new(2, Some(Biome::Lush), None, false, None, None),
                            ],
                        ),
                    ];
                    let mut case = GalaxyModel::new();
                    case.player_state = Some(PlayerState::new(
                        physical,
                        physical_galaxy,
                        None,
                        None,
                        7,
                        8,
                        9,
                    ));
                    case.set_active_galaxy(opposite_galaxy);
                    let player = case.player_state.as_ref().expect("matrix player state");
                    assert_eq!(player.current_reality, player.current_address.reality_index);
                    let target = match state {
                        "absent" => None,
                        "marked" => None,
                        "empty" => Some(System::new(
                            GalacticAddress::from_packed(
                                physical_id.system_address(),
                                physical_galaxy,
                            ),
                            None,
                            None,
                            None,
                            vec![],
                        )),
                        "unnamed" | "duplicate" => Some(System::new(
                            GalacticAddress::from_packed(
                                physical_id.system_address(),
                                physical_galaxy,
                            ),
                            None,
                            None,
                            None,
                            vec![Planet::new(
                                5,
                                Some(Biome::Toxic),
                                None,
                                false,
                                Some("U2".into()),
                                None,
                            )],
                        )),
                        "named" => Some(System::new(
                            GalacticAddress::from_packed(
                                physical_id.system_address(),
                                physical_galaxy,
                            ),
                            Some("Physical".into()),
                            None,
                            None,
                            vec![
                                Planet::new(
                                    5,
                                    Some(Biome::Toxic),
                                    None,
                                    false,
                                    Some("U2".into()),
                                    None,
                                ),
                                Planet::new(
                                    6,
                                    Some(Biome::Lush),
                                    None,
                                    false,
                                    Some("U3".into()),
                                    None,
                                ),
                            ],
                        )),
                        _ => unreachable!(),
                    };
                    let target_first = reverse_order;
                    if target_first {
                        if state == "marked" {
                            case.insert_player_placeholder(physical);
                        }
                        if let Some(target) = target.clone() {
                            case.insert_system(target);
                        }
                        for index in if reverse_order { [1, 0] } else { [0, 1] } {
                            case.insert_system(decoys[index].clone());
                        }
                    } else {
                        for index in if reverse_order { [1, 0] } else { [0, 1] } {
                            case.insert_system(decoys[index].clone());
                        }
                        if state == "marked" {
                            case.insert_player_placeholder(physical);
                        }
                        if let Some(target) = target.clone() {
                            case.insert_system(target);
                        }
                    }
                    if state == "duplicate" {
                        let before_duplicate = snapshot(&case);
                        case.insert_system(System::new(
                            GalacticAddress::from_packed(
                                physical_id.system_address(),
                                physical_galaxy,
                            ),
                            Some("Ignored duplicate".into()),
                            None,
                            None,
                            vec![Planet::new(
                                5,
                                Some(Biome::Toxic),
                                None,
                                false,
                                Some("U2".into()),
                                None,
                            )],
                        ));
                        assert_eq!(snapshot(&case), before_duplicate);
                    }
                    let before_query = snapshot(&case);
                    let actual = build_where_am_i_json(&case).unwrap();
                    let (name, planet_count) = match state {
                        "absent" | "marked" => ("(unknown)", 0),
                        "empty" => ("-", 0),
                        "unnamed" | "duplicate" => ("-", 1),
                        "named" => ("Physical", 2),
                        _ => unreachable!(),
                    };
                    let portal = "500200000000";
                    assert_eq!(
                        actual,
                        json!({
                            "system": name,
                            "planets_in_system": planet_count,
                            "galaxy": if physical_galaxy == 0 { "Euclid" } else { "Eissentam" },
                            "voxel_x": 0,
                            "voxel_y": 0,
                            "voxel_z": 0,
                            "solar_system_index": 2,
                            "portal_glyphs_hex": portal,
                            "portal_glyphs_emoji": hex_to_emoji(portal),
                            "signal_booster": "07FF:007F:07FF:0002",
                        }),
                        "state={state} physical_galaxy={physical_galaxy} reverse_order={reverse_order}"
                    );
                    assert_eq!(snapshot(&case), before_query);
                }
            }
        }
    }

    #[tokio::test]
    async fn test_where_am_i_without_player_keeps_existing_error() {
        assert_eq!(
            build_where_am_i_json(&GalaxyModel::new()).unwrap_err(),
            "Player position not available"
        );
        let model = test_model();
        model.write().await.player_state = None;
        let tools = NmsTools::new(model);
        let result = tools.call("where_am_i", json!({})).unwrap().await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_galaxy_stats_returns_counts() {
        let tools = NmsTools::new(test_model());
        let result = tools.call("galaxy_stats", json!({})).unwrap().await;
        assert!(result.is_ok());
        let ctr = result.unwrap();
        let text = extract_text(&ctr);
        let v: Value = serde_json::from_str(&text).expect("valid JSON");
        assert!(v["systems"].as_u64().unwrap() >= 3);
        assert!(v["planets"].as_u64().unwrap() >= 3);
    }

    #[tokio::test]
    async fn test_search_planets_all() {
        let tools = NmsTools::new(test_model());
        let result = tools.call("search_planets", json!({})).unwrap().await;
        assert!(result.is_ok());
        let ctr = result.unwrap();
        let text = extract_text(&ctr);
        let v: Value = serde_json::from_str(&text).expect("valid JSON");
        assert!(v["count"].as_u64().unwrap() > 0);
    }

    #[tokio::test]
    async fn test_search_planets_invalid_biome() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call("search_planets", json!({"biome": "NotABiome"}))
            .unwrap()
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_whats_nearby_default() {
        let tools = NmsTools::new(test_model());
        let result = tools.call("whats_nearby", json!({})).unwrap().await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_whats_nearby_with_count() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call("whats_nearby", json!({"count": 1}))
            .unwrap()
            .await;
        assert!(result.is_ok());
        let ctr = result.unwrap();
        let text = extract_text(&ctr);
        let v: Value = serde_json::from_str(&text).expect("valid JSON");
        assert!(v["count"].as_u64().unwrap() <= 1);
    }

    #[tokio::test]
    async fn test_show_base_existing() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call("show_base", json!({"name": "Alpha Base"}))
            .unwrap()
            .await;
        assert!(result.is_ok());
        let ctr = result.unwrap();
        let text = extract_text(&ctr);
        let v: Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(v["name"], "Alpha Base");
    }

    #[tokio::test]
    async fn test_show_base_not_found() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call("show_base", json!({"name": "No Such Base"}))
            .unwrap()
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_show_base_missing_name() {
        let tools = NmsTools::new(test_model());
        let result = tools.call("show_base", json!({})).unwrap().await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_show_system_missing_name() {
        let tools = NmsTools::new(test_model());
        let result = tools.call("show_system", json!({})).unwrap().await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_convert_glyphs() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call("convert_coordinates", json!({"glyphs": "01717D8A4EA2"}))
            .unwrap()
            .await;
        assert!(result.is_ok());
        let ctr = result.unwrap();
        let text = extract_text(&ctr);
        let v: Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(v["portal_glyphs_hex"], "01717D8A4EA2");
        assert!(v.get("signal_booster").is_some());
    }

    #[tokio::test]
    async fn test_convert_galactic_address() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call(
                "convert_coordinates",
                json!({"galactic_address": "0x01717D8A4EA2"}),
            )
            .unwrap()
            .await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_convert_no_input_errors() {
        let tools = NmsTools::new(test_model());
        let result = tools.call("convert_coordinates", json!({})).unwrap().await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_convert_bad_glyphs_length() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call("convert_coordinates", json!({"glyphs": "ABC"}))
            .unwrap()
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_convert_bad_hex() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call("convert_coordinates", json!({"glyphs": "ZZZZZZZZZZZZ"}))
            .unwrap()
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_plan_route_requires_targets_or_biome() {
        let tools = NmsTools::new(test_model());
        let result = tools.call("plan_route", json!({})).unwrap().await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_plan_route_empty_targets_errors() {
        let tools = NmsTools::new(test_model());
        let result = tools
            .call("plan_route", json!({"targets": []}))
            .unwrap()
            .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_parse_biome_arg_valid() {
        let args = json!({"biome": "Lush"});
        assert_eq!(parse_biome_arg(&args, "biome").unwrap(), Some(Biome::Lush));
    }

    #[tokio::test]
    async fn test_parse_biome_arg_invalid() {
        let args = json!({"biome": "NotReal"});
        assert!(parse_biome_arg(&args, "biome").is_err());
    }

    #[tokio::test]
    async fn test_parse_biome_arg_missing() {
        let args = json!({});
        assert_eq!(parse_biome_arg(&args, "biome").unwrap(), None);
    }

    #[tokio::test]
    async fn test_model_updates_after_delta() {
        let model = test_model();
        let count_before = model.read().await.system_count();

        let new_sys = nms_core::System::new(
            GalacticAddress::new(500, 10, -300, 0x999, 0, 0),
            Some("New System".into()),
            None,
            None,
            vec![],
        );
        let delta = nms_core::SaveDelta {
            new_systems: vec![new_sys],
            new_planets: vec![],
            player_moved: None,
            new_bases: vec![],
            modified_bases: vec![],
        };

        {
            let mut m = model.write().await;
            m.apply_delta(&delta);
        }

        assert_eq!(model.read().await.system_count(), count_before + 1);
    }

    #[tokio::test]
    async fn test_tools_see_updated_model() {
        let model = test_model();
        let tools = NmsTools::new(Arc::clone(&model));

        let result1 = tools
            .call("galaxy_stats", json!({}))
            .unwrap()
            .await
            .unwrap();
        let text1 = extract_text(&result1);
        let v1: Value = serde_json::from_str(&text1).expect("valid JSON");
        let initial_count = v1["systems"].as_u64().unwrap();

        // Apply delta
        {
            let mut m = model.write().await;
            let new_sys = nms_core::System::new(
                GalacticAddress::new(600, 20, -400, 0xAAA, 0, 0),
                Some("Delta System".into()),
                None,
                None,
                vec![],
            );
            m.apply_delta(&nms_core::SaveDelta {
                new_systems: vec![new_sys],
                new_planets: vec![],
                player_moved: None,
                new_bases: vec![],
                modified_bases: vec![],
            });
        }

        // Stats should reflect new system
        let result2 = tools
            .call("galaxy_stats", json!({}))
            .unwrap()
            .await
            .unwrap();
        let text2 = extract_text(&result2);
        let v2: Value = serde_json::from_str(&text2).expect("valid JSON");
        assert_eq!(v2["systems"].as_u64().unwrap(), initial_count + 1);
    }

    #[tokio::test]
    async fn test_concurrent_read_locks() {
        let model = test_model();
        let tools1 = NmsTools::new(Arc::clone(&model));
        let tools2 = NmsTools::new(Arc::clone(&model));

        // Two concurrent tool calls should not deadlock
        let (r1, r2) = tokio::join!(
            tools1.call("where_am_i", json!({})).unwrap(),
            tools2.call("galaxy_stats", json!({})).unwrap(),
        );
        assert!(r1.is_ok());
        assert!(r2.is_ok());
    }

    fn extract_text(ctr: &CallToolResult) -> String {
        ctr.content
            .iter()
            .filter_map(|c| c.as_text().map(|t| t.text.clone()))
            .collect::<Vec<_>>()
            .join("")
    }
}
