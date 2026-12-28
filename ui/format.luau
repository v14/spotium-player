-- Numbers as text: times, lengths and counts.

local M = {}

-- 1234567 as "1,234,567".
function M.count(n: number): string
	local text = tostring(math.floor(n))
	local out = text:reverse():gsub("(%d%d%d)", "%1,"):reverse()
	return if out:sub(1, 1) == "," then out:sub(2) else out
end

function M.songs(n: number): string
	return if n == 1 then "1 song" else `{M.count(n)} songs`
end

-- A song's length or place: "3:07", "1:02:45".
function M.clock(ms: number): string
	local s = math.max(0, math.floor(ms / 1000))
	local h, m = s // 3600, s % 3600 // 60
	if h > 0 then
		return string.format("%d:%02d:%02d", h, m, s % 60)
	end
	return string.format("%d:%02d", m, s % 60)
end

-- A page's length: "45 min", "2 hr 10 min", "85 hr 33 min".
function M.length(ms: number): string
	local minutes = math.max(1, math.floor(ms / 60000 + 0.5))
	if minutes < 60 then
		return `{minutes} min`
	end
	local h, m = minutes // 60, minutes % 60
	if m == 0 then
		return `{M.count(h)} hr`
	end
	return `{M.count(h)} hr {m} min`
end

-- "#rrggbb" with an alpha of 0 to 1, or nil for anything else.
function M.alpha(color: string?, a: number): string?
	if type(color) ~= "string" or not color:match("^#%x%x%x%x%x%x$") then
		return nil
	end
	return string.format("%s%02x", color, math.floor(math.clamp(a, 0, 1) * 255 + 0.5))
end

return M
