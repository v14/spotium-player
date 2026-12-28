-- The heart of the song that plays.

local B = require("../bridge")
local Heart = require("./heart")

return function(props: { id: string, size: number?, glyph: number? }): Node
	return Heart {
		id = props.id,
		size = props.size,
		glyph = props.glyph,
		uri = function()
			local p = B.player:get()
			return if p then p.uri else nil
		end,
		liked = function()
			local p = B.player:get()
			return p ~= nil and p.liked
		end,
		invisible = function()
			local p = B.player:get()
			return p == nil or p.dj ~= nil
		end,
	}
end
