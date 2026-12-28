-- The built-in themes, each a small palette a scheme; `derive.luau` works
-- out everything else. The palettes from Zeron on are those of the VS Code
-- themes they are named after, as Zeron has them (see licenses/Zeron-MIT.txt).

export type Palette = {
	-- What the songs lie on, and what stands out on it.
	background: string,
	raised: string?,
	text: string,
	muted: string?,
	faint: string?,
	accent: string,
	danger: string?,
	-- The window behind the panels, and the panels.
	shell: string?,
	card: string?,
}

export type Theme = {
	id: string,
	name: string,
	dark: Palette?,
	light: Palette?,
	-- Its play button and chips wear the accent whatever the listener chose.
	bold: boolean?,
	own: boolean?,
	from: string?,
}

local LIST: { Theme } = {
	{
		-- Drawn from ds/themes/, which has more to say than a palette. These
		-- are for its preview and for starting a theme from it, and are
		-- already where `derive.luau` leaves them alone.
		id = "spotium",
		name = "Spotium",
		dark = { background = "#131316", raised = "#2a2a2f", text = "#ededef", muted = "#a3a3a5", faint = "#8d8d90", accent = "#7fd9b0", danger = "#f87777", shell = "#08080a", card = "#1a1a1e" },
		light = { background = "#ffffff", raised = "#ececee", text = "#1b1b1d", muted = "#5c5c5e", faint = "#646466", accent = "#0a6b49", danger = "#b62525", shell = "#e9e9ec", card = "#fbfbfc" },
	},
	{
		id = "evergreen",
		name = "Evergreen",
		bold = true,
		dark = { background = "#121212", raised = "#2a2a2a", text = "#ffffff", muted = "#b3b3b3", faint = "#8f8f8f", accent = "#1ed760", danger = "#f3727f", shell = "#000000", card = "#181818" },
	},
	{
		id = "zeron",
		name = "Zeron",
		dark = { background = "#060606", raised = "#343438", text = "#e8e8ea", muted = "#a9a9ae", faint = "#85858a", accent = "#8b7cf6", danger = "#f87171", shell = "#0d0d0d", card = "#0e0e0e" },
		light = { background = "#ffffff", raised = "#ededf0", text = "#303035", muted = "#62626a", faint = "#797981", accent = "#5b43e8", danger = "#dc2626", shell = "#f3f3f5", card = "#ffffff" },
	},
	{
		id = "night-owl",
		name = "Night Owl",
		dark = { background = "#011627", raised = "#0b253a", text = "#d6deeb", muted = "#8ca6ba", faint = "#637777", accent = "#82aaff", danger = "#ef5350", shell = "#01111d", card = "#071d2e" },
		light = { background = "#fbfbfb", raised = "#d3e8f8", text = "#403f53", muted = "#66657a", faint = "#7a8297", accent = "#4876d6", danger = "#de3d3b", shell = "#f0f0f0", card = "#ffffff" },
	},
	{
		id = "catppuccin",
		name = "Catppuccin",
		dark = { background = "#1e1e2e", raised = "#313244", text = "#cdd6f4", muted = "#a6adc8", faint = "#9399b2", accent = "#cba6f7", danger = "#f38ba8", shell = "#181825", card = "#242436" },
		light = { background = "#eff1f5", raised = "#dce0e8", text = "#4c4f69", muted = "#5c5f77", faint = "#6c6f85", accent = "#8839ef", danger = "#d20f39", shell = "#e6e9ef", card = "#f7f8fa" },
	},
	{
		id = "tokyo-night",
		name = "Tokyo Night",
		dark = { background = "#1a1b26", raised = "#292e42", text = "#c0caf5", muted = "#9aa5ce", faint = "#7f87ad", accent = "#7aa2f7", danger = "#f7768e", shell = "#16161e", card = "#1f2335" },
		light = { background = "#d5d6db", raised = "#bfc0c6", text = "#343b59", muted = "#485e7d", faint = "#5a6378", accent = "#34548a", danger = "#8c4351", shell = "#cbccd1", card = "#e1e2e7" },
	},
	{
		id = "github",
		name = "GitHub",
		dark = { background = "#0d1117", raised = "#21262d", text = "#e6edf3", muted = "#8b949e", faint = "#6e7681", accent = "#2f81f7", danger = "#f85149", shell = "#010409", card = "#161b22" },
		light = { background = "#ffffff", raised = "#d0d7de", text = "#1f2328", muted = "#656d76", faint = "#818b98", accent = "#0969da", danger = "#cf222e", shell = "#f6f8fa", card = "#ffffff" },
	},
	{
		id = "gruvbox",
		name = "Gruvbox",
		dark = { background = "#282828", raised = "#504945", text = "#ebdbb2", muted = "#bdae93", faint = "#928374", accent = "#8ec07c", danger = "#fb4934", shell = "#1d2021", card = "#32302f" },
		light = { background = "#fbf1c7", raised = "#d5c4a1", text = "#3c3836", muted = "#665c54", faint = "#7c6f64", accent = "#076678", danger = "#9d0006", shell = "#f2e5bc", card = "#f9f5d7" },
	},
	{
		id = "rose-pine",
		name = "Rosé Pine",
		dark = { background = "#232136", raised = "#393552", text = "#e0def4", muted = "#908caa", faint = "#6e6a86", accent = "#c4a7e7", danger = "#eb6f92", shell = "#1f1d2e", card = "#2a273f" },
		light = { background = "#faf4ed", raised = "#dfdad9", text = "#575279", muted = "#6d6984", faint = "#9893a5", accent = "#907aa9", danger = "#b4637a", shell = "#f2e9e1", card = "#fffaf3" },
	},
	{
		id = "ayu",
		name = "Ayu",
		dark = { background = "#10141c", raised = "#1b1f29", text = "#bfbdb6", muted = "#8a9199", faint = "#5a6673", accent = "#e6b450", danger = "#d95757", shell = "#0d1017", card = "#141821" },
		light = { background = "#fcfcfc", raised = "#e6e9ed", text = "#5c6166", muted = "#68727f", faint = "#969da8", accent = "#ce8014", danger = "#e65050", shell = "#f8f9fa", card = "#fafafa" },
	},
	{
		id = "vscode-default",
		name = "VS Code Default",
		dark = { background = "#1e1e1e", raised = "#2a2d2e", text = "#d4d4d4", muted = "#a8a8a8", faint = "#858585", accent = "#007acc", danger = "#f48771", shell = "#181818", card = "#252526" },
		light = { background = "#ffffff", raised = "#e8e8e8", text = "#1f1f1f", muted = "#616161", faint = "#767676", accent = "#0078d4", danger = "#a1260d", shell = "#f3f3f3", card = "#ffffff" },
	},
	{
		id = "winter-is-coming",
		name = "Winter is Coming",
		dark = { background = "#011627", raised = "#0b253a", text = "#d6deeb", muted = "#8ca6ba", faint = "#5f7e97", accent = "#219fd5", danger = "#ef5350", shell = "#01111d", card = "#071d2e" },
		light = { background = "#ffffff", raised = "#e5e5e5", text = "#1857a4", muted = "#62626a", faint = "#66768a", accent = "#2f86d2", danger = "#de3d3b", shell = "#f3f3f3", card = "#ffffff" },
	},
	{
		id = "dracula",
		name = "Dracula",
		dark = { background = "#282a36", raised = "#44475a", text = "#f8f8f2", muted = "#c5c8c6", faint = "#9a9cab", accent = "#bd93f9", danger = "#ff5555", shell = "#21222c", card = "#2d303e" },
	},
	{
		id = "nord",
		name = "Nord",
		dark = { background = "#2e3440", raised = "#434c5e", text = "#d8dee9", muted = "#aeb6c4", faint = "#7f899b", accent = "#88c0d0", danger = "#bf616a", shell = "#292e39", card = "#3b4252" },
	},
	{
		id = "one-dark-pro",
		name = "One Dark Pro",
		dark = { background = "#282c34", raised = "#2c313a", text = "#abb2bf", muted = "#9da5b4", faint = "#7f848e", accent = "#528bff", danger = "#e05561", shell = "#21252b", card = "#21252b" },
	},
	{
		id = "atom-one-dark",
		name = "Atom One Dark",
		dark = { background = "#282c34", raised = "#2c313a", text = "#abb2bf", muted = "#9da5b4", faint = "#5c6370", accent = "#528bff", danger = "#e06c75", shell = "#21252b", card = "#21252b" },
	},
	{
		id = "ayu-mirage",
		name = "Ayu Mirage",
		dark = { background = "#242936", raised = "#343d4d", text = "#cccac2", muted = "#8a94a6", faint = "#6e7c8f", accent = "#ffcc66", danger = "#ff6666", shell = "#1f2430", card = "#282e3b" },
	},
	{
		id = "palenight",
		name = "Palenight",
		dark = { background = "#292d3e", raised = "#34384c", text = "#eeffff", muted = "#a6accd", faint = "#697098", accent = "#82aaff", danger = "#ff5572", shell = "#232635", card = "#292d3e" },
	},
	{
		id = "synthwave-84",
		name = "SynthWave ’84",
		dark = { background = "#262335", raised = "#37294d", text = "#ffffff", muted = "#b8b5c6", faint = "#848bbd", accent = "#ff7edb", danger = "#fe4450", shell = "#241b2f", card = "#2a2139" },
	},
	{
		id = "shades-of-purple",
		name = "Shades of Purple",
		dark = { background = "#2d2b55", raised = "#393668", text = "#ffffff", muted = "#b8afea", faint = "#8d84c7", accent = "#fad000", danger = "#ec3a37", shell = "#222244", card = "#1e1e3f" },
	},
	{
		id = "cobalt2",
		name = "Cobalt2",
		dark = { background = "#193549", raised = "#20455e", text = "#ffffff", muted = "#b7c9d3", faint = "#7da1b5", accent = "#ffc600", danger = "#ff628c", shell = "#15232d", card = "#122738" },
	},
	{
		id = "andromeda",
		name = "Andromeda",
		dark = { background = "#23262e", raised = "#2d313b", text = "#d5ced9", muted = "#a6a0aa", faint = "#746f77", accent = "#00e8c6", danger = "#ee5d43", shell = "#1e2027", card = "#23262e" },
	},
}

local M = {}

M.LIST = LIST
M.DEFAULT = LIST[1]
-- A palette's colours in the order the editor asks for them.
M.ROLES = { "background", "raised", "text", "muted", "faint", "accent", "danger", "shell", "card" }

function M.built_in(id: string): Theme?
	for _, theme in LIST do
		if theme.id == id then
			return theme
		end
	end
	return nil
end

export type Accent = { id: string, name: string, dark: string, light: string }

-- Accents to wear in place of a theme's own.
M.ACCENTS = {
	{ id = "mint", name = "Mint", dark = "#7fd9b0", light = "#0b7a53" },
	{ id = "green", name = "Spotify green", dark = "#1ed760", light = "#117a37" },
	{ id = "teal", name = "Teal", dark = "#4fd1d9", light = "#0b7480" },
	{ id = "blue", name = "Blue", dark = "#7ab0ff", light = "#1f62d0" },
	{ id = "violet", name = "Violet", dark = "#b09cff", light = "#6a48d7" },
	{ id = "pink", name = "Pink", dark = "#ff94c8", light = "#b92b75" },
	{ id = "red", name = "Red", dark = "#ff8a8a", light = "#c22f38" },
	{ id = "orange", name = "Orange", dark = "#ffab66", light = "#a34e08" },
	{ id = "yellow", name = "Yellow", dark = "#f2d15c", light = "#7d6000" },
} :: { Accent }

return M
