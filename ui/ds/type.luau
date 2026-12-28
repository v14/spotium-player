-- Text sizes and line heights that follow the listener's own text size.
-- Named after what they are at the size the app is drawn for, 13 points:
-- `text_size = "$type.13", line_height = "$line.19"`.

local M = {}

M.BODY = 13

-- By name, what each is at that size. Written out below for the checker.
local TYPE: { [string]: number } = { ["12.5"] = 12.5, ["13.5"] = 13.5, ["14.5"] = 14.5, ["15.5"] = 15.5 }
local LINE: { [string]: number } = {}
for points = 9, 96 do
	TYPE[tostring(points)] = points
end
for points = 10, 110 do
	LINE[tostring(points)] = points
end

ui.theme.tokens {
	type = {
		["9"] = 9, ["10"] = 10, ["11"] = 11, ["12"] = 12, ["12.5"] = 12.5, ["13"] = 13, ["13.5"] = 13.5,
		["14"] = 14, ["14.5"] = 14.5, ["15"] = 15, ["15.5"] = 15.5, ["16"] = 16, ["17"] = 17, ["18"] = 18,
		["19"] = 19, ["20"] = 20, ["21"] = 21, ["22"] = 22, ["23"] = 23, ["24"] = 24, ["25"] = 25, ["26"] = 26,
		["27"] = 27, ["28"] = 28, ["29"] = 29, ["30"] = 30, ["31"] = 31, ["32"] = 32, ["33"] = 33, ["34"] = 34,
		["35"] = 35, ["36"] = 36, ["37"] = 37, ["38"] = 38, ["39"] = 39, ["40"] = 40, ["41"] = 41, ["42"] = 42,
		["43"] = 43, ["44"] = 44, ["45"] = 45, ["46"] = 46, ["47"] = 47, ["48"] = 48, ["49"] = 49, ["50"] = 50,
		["51"] = 51, ["52"] = 52, ["53"] = 53, ["54"] = 54, ["55"] = 55, ["56"] = 56, ["57"] = 57, ["58"] = 58,
		["59"] = 59, ["60"] = 60, ["61"] = 61, ["62"] = 62, ["63"] = 63, ["64"] = 64, ["65"] = 65, ["66"] = 66,
		["67"] = 67, ["68"] = 68, ["69"] = 69, ["70"] = 70, ["71"] = 71, ["72"] = 72, ["73"] = 73, ["74"] = 74,
		["75"] = 75, ["76"] = 76, ["77"] = 77, ["78"] = 78, ["79"] = 79, ["80"] = 80, ["81"] = 81, ["82"] = 82,
		["83"] = 83, ["84"] = 84, ["85"] = 85, ["86"] = 86, ["87"] = 87, ["88"] = 88, ["89"] = 89, ["90"] = 90,
		["91"] = 91, ["92"] = 92, ["93"] = 93, ["94"] = 94, ["95"] = 95, ["96"] = 96,
	},
	line = {
		["10"] = 10, ["11"] = 11, ["12"] = 12, ["13"] = 13, ["14"] = 14, ["15"] = 15, ["16"] = 16, ["17"] = 17,
		["18"] = 18, ["19"] = 19, ["20"] = 20, ["21"] = 21, ["22"] = 22, ["23"] = 23, ["24"] = 24, ["25"] = 25,
		["26"] = 26, ["27"] = 27, ["28"] = 28, ["29"] = 29, ["30"] = 30, ["31"] = 31, ["32"] = 32, ["33"] = 33,
		["34"] = 34, ["35"] = 35, ["36"] = 36, ["37"] = 37, ["38"] = 38, ["39"] = 39, ["40"] = 40, ["41"] = 41,
		["42"] = 42, ["43"] = 43, ["44"] = 44, ["45"] = 45, ["46"] = 46, ["47"] = 47, ["48"] = 48, ["49"] = 49,
		["50"] = 50, ["51"] = 51, ["52"] = 52, ["53"] = 53, ["54"] = 54, ["55"] = 55, ["56"] = 56, ["57"] = 57,
		["58"] = 58, ["59"] = 59, ["60"] = 60, ["61"] = 61, ["62"] = 62, ["63"] = 63, ["64"] = 64, ["65"] = 65,
		["66"] = 66, ["67"] = 67, ["68"] = 68, ["69"] = 69, ["70"] = 70, ["71"] = 71, ["72"] = 72, ["73"] = 73,
		["74"] = 74, ["75"] = 75, ["76"] = 76, ["77"] = 77, ["78"] = 78, ["79"] = 79, ["80"] = 80, ["81"] = 81,
		["82"] = 82, ["83"] = 83, ["84"] = 84, ["85"] = 85, ["86"] = 86, ["87"] = 87, ["88"] = 88, ["89"] = 89,
		["90"] = 90, ["91"] = 91, ["92"] = 92, ["93"] = 93, ["94"] = 94, ["95"] = 95, ["96"] = 96, ["97"] = 97,
		["98"] = 98, ["99"] = 99, ["100"] = 100, ["101"] = 101, ["102"] = 102, ["103"] = 103, ["104"] = 104,
		["105"] = 105, ["106"] = 106, ["107"] = 107, ["108"] = 108, ["109"] = 109, ["110"] = 110,
	},
}

local function nearest(of: { [string]: number }, name: string, points: number): string
	points = math.round(points * 2) / 2
	if of[tostring(points)] == nil then
		points = math.clamp(math.round(points), if name == "type" then 9 else 10, if name == "type" then 96 else 110)
	end
	return `${name}.{points}`
end

-- For a size that is worked out rather than written.
function M.size(points: number): string
	return nearest(TYPE, "type", points)
end

function M.line(points: number): string
	return nearest(LINE, "line", points)
end

-- zgx's own sizes, which its tooltips and widgets are drawn in.
local ZGX: { [string]: { number } } = { xs = { 11, 16 }, sm = { 13, 18 }, md = { 16, 22 }, lg = { 18, 24 }, xl = { 22, 28 }, xxl = { 28, 34 } }

-- What a theme sets for body text of `body` points.
function M.tokens(body: number, into: { [string]: any })
	local by = body / M.BODY
	if by == 1 then
		return
	end
	for name, points in TYPE do
		into[`type.{name}`] = math.round(points * by * 2) / 2
	end
	for name, points in LINE do
		into[`line.{name}`] = math.round(points * by)
	end
	for name, both in ZGX do
		into[`font.size.{name}`] = both[1] * by
		into[`font.line.{name}`] = math.round(both[2] * by)
	end
end

return M
