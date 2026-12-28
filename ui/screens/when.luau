-- Moments as words. Times come in milliseconds since 1970.

local M = {}

local MONTHS = { "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec" }
local DAY = 86400

local function parts(seconds: number): any
	return os.date("*t", seconds)
end

local function noon(seconds: number): number
	local t = parts(seconds)
	return os.time { year = t.year, month = t.month, day = t.day, hour = 12 }
end

-- "Today", "Yesterday", "12 Mar", "12 Mar 2024".
function M.day(ms: number): string
	local at = parts(ms / 1000)
	local days = math.round((noon(os.time()) - noon(ms / 1000)) / DAY)
	if days == 0 then
		return "Today"
	elseif days == 1 then
		return "Yesterday"
	elseif days == -1 then
		return "Tomorrow"
	end
	local text = `{at.day} {MONTHS[at.month]}`
	return if at.year == parts(os.time()).year then text else `{text} {at.year}`
end

-- The month and the day of a concert, for its tile. Its own words come
-- first: they are of the clock on its wall, and `at` is of this one.
function M.date(words: string?, ms: number?): (string?, string?)
	if words then
		local day, month = words:match("(%d+) (%a%a%a)")
		if day and month then
			return month, day
		end
	end
	if ms then
		local at = parts(ms / 1000)
		return MONTHS[at.month], tostring(at.day)
	end
	return nil, nil
end

-- What is left of an episode: "12 min left", or how long it is.
function M.left(length: number?, progress: number?, finished: boolean?): string?
	if finished then
		return "Played"
	elseif length == nil then
		return nil
	end
	local rest = math.max(1, math.floor((length - (progress or 0)) / 60000 + 0.5))
	local words = if rest < 60 then `{rest} min` elseif rest % 60 == 0 then `{rest // 60} hr` else `{rest // 60} hr {rest % 60} min`
	return if (progress or 0) > 0 then `{words} left` else words
end

return M
