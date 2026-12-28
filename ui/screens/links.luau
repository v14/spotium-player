-- A link to something on Spotify, pasted where one searches: it opens rather
-- than being looked for.

local M = {}

local LIKE = { "^spotify:%a[%w%-]*:%S+$", "^https?://open%.spotify%.com/%S+$", "^open%.spotify%.com/%S+$", "^spotium://%S+$" }

-- The address in some words, when they are nothing but one.
function M.of(words: string): string?
	local text = words:match("^%s*(.-)%s*$") or ""
	for _, like in LIKE do
		if text:find(like) then
			return if text:find("^open%.") then `https://{text}` else text
		end
	end
	return nil
end

-- Whether they were put in at once rather than typed.
function M.pasted(before: string, now: string): boolean
	return #now - #before > 6
end

return M
