-- What can lie over a background picture. Each effect draws once for each
-- picture and size and then rests: none of them reads the time.

export type Effect = {
	id: string,
	name: string,
	-- One short line for the settings.
	about: string,
	shader: LayerShader?,
	-- How light a grey of the picture can come out, and how dark.
	light: (number) -> number,
	dark: (number) -> number,
}

local function same(grey: number): number
	return grey
end

-- Dots of four levels a channel, set by a square of 8 by 8 thresholds.
local DITHER = ui.layer_shader([[
fn layer(input: LayerInput) -> vec4<f32> {
	let cell = floor(input.p / 2.0);
	let seen = zgx_sample((cell + 0.5) * 2.0);
	let x = u32(cell.x) & 7u;
	let y = u32(cell.y) & 7u;
	let q = x ^ y;
	// The thresholds in order: the bits of the place, woven and turned round.
	let order = ((q & 1u) << 5u) | ((y & 1u) << 4u) | ((q & 2u) << 2u) | ((y & 2u) << 1u) | ((q & 4u) >> 1u) | ((y & 4u) >> 2u);
	let threshold = (f32(order) + 0.5) / 64.0;
	return vec4<f32>(floor(clamp(seen.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 3.0 + threshold) / 3.0, seen.a);
}]])

-- Signs of five by five squares, one bit a square, from the emptiest to the
-- fullest, in the picture's own colours.
local ASCII = ui.layer_shader([[
fn glyph(level: i32) -> u32 {
	switch level {
		case 0: { return 0u; }
		case 1: { return 4194304u; }
		case 2: { return 131200u; }
		case 3: { return 14336u; }
		case 4: { return 145536u; }
		case 5: { return 1016800u; }
		case 6: { return 15255086u; }
		case 7: { return 27070835u; }
		case 8: { return 11512810u; }
		default: { return 31905710u; }
	}
}
fn layer(input: LayerInput) -> vec4<f32> {
	let size = vec2<f32>(9.0, 12.0);
	let cell = floor(input.p / size);
	let middle = (cell + 0.5) * size;
	let a = zgx_sample(middle + vec2<f32>(-2.0, -3.0));
	let b = zgx_sample(middle + vec2<f32>(2.0, -3.0));
	let c = zgx_sample(middle + vec2<f32>(-2.0, 3.0));
	let d = zgx_sample(middle + vec2<f32>(2.0, 3.0));
	let seen = (a + b + c + d) * 0.25;
	let grey = dot(seen.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
	let bits = glyph(i32(clamp(grey * 11.0, 0.0, 9.0)));
	let at = floor((input.p - cell * size - vec2<f32>(0.75, 1.0)) / vec2<f32>(1.5, 2.0));
	var ink = 0.0;
	if (at.x >= 0.0 && at.x < 5.0 && at.y >= 0.0 && at.y < 5.0) {
		ink = f32((bits >> u32(at.y * 5.0 + at.x)) & 1u);
	}
	let lit = min(seen.rgb * 1.2 + 0.08, vec3<f32>(1.0));
	return vec4<f32>(mix(seen.rgb * 0.3, lit, ink), seen.a);
}]])

-- A printer's dots on a slanted grid, larger where the picture is lighter.
local HALFTONE = ui.layer_shader([[
fn layer(input: LayerInput) -> vec4<f32> {
	let turn = mat2x2<f32>(0.7071068, 0.7071068, -0.7071068, 0.7071068);
	let back = mat2x2<f32>(0.7071068, -0.7071068, 0.7071068, 0.7071068);
	let step = 6.0;
	let q = turn * input.p;
	let middle = (floor(q / step) + 0.5) * step;
	let seen = zgx_sample(back * middle);
	let grey = dot(seen.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
	let radius = 0.6 + sqrt(clamp(grey, 0.0, 1.0)) * 2.5;
	let soft = 0.75 / max(input.scale, 1.0);
	let ink = 1.0 - smoothstep(radius - soft, radius + soft, length(q - middle));
	return vec4<f32>(mix(seen.rgb * 0.35, min(seen.rgb * 1.2, vec3<f32>(1.0)), ink), seen.a);
}]])

-- A tube's lines, with red and blue a little apart.
local SCANLINES = ui.layer_shader([[
fn layer(input: LayerInput) -> vec4<f32> {
	let seen = zgx_sample(input.p);
	let red = zgx_sample(input.p - vec2<f32>(0.75, 0.0)).r;
	let blue = zgx_sample(input.p + vec2<f32>(0.75, 0.0)).b;
	let wave = 0.5 + 0.5 * cos(input.p.y * 6.2831853 / 3.0);
	return vec4<f32>(vec3<f32>(red, seen.g, blue) * mix(0.5, 1.0, smoothstep(0.1, 0.7, wave)), seen.a);
}]])

local M = {}

M.list = {
	{ id = "none", name = "None", about = "The image as it is.", light = same, dark = same },
	{
		id = "dither",
		name = "Dither",
		about = "Fine dots in a few colours.",
		shader = DITHER,
		light = function(grey: number): number
			return math.ceil(grey * 3 - 0.02) / 3
		end,
		dark = function(grey: number): number
			return math.floor(grey * 3 + 0.02) / 3
		end,
	},
	{
		id = "ascii",
		name = "ASCII",
		about = "Drawn in letters and signs.",
		shader = ASCII,
		light = function(grey: number): number
			return math.min(grey * 1.2 + 0.08, 1)
		end,
		dark = function(grey: number): number
			return grey * 0.3
		end,
	},
	{
		id = "halftone",
		name = "Halftone",
		about = "Printed dots, large and small.",
		shader = HALFTONE,
		light = function(grey: number): number
			return math.min(grey * 1.2, 1)
		end,
		dark = function(grey: number): number
			return grey * 0.35
		end,
	},
	{
		id = "scanlines",
		name = "Scanlines",
		about = "The lines of an old screen.",
		shader = SCANLINES,
		light = same,
		dark = function(grey: number): number
			return grey * 0.5
		end,
	},
} :: { Effect }

local by_id: { [string]: Effect } = {}
for _, effect in M.list do
	by_id[effect.id] = effect
end

-- An effect this version does not know shows the picture as it is.
function M.get(id: string?): Effect
	return by_id[id or "none"] or by_id.none
end

return M
