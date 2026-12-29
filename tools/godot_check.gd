# Checks an export in Godot. Put walk.png, walk.tres and walk_01.png ... into the folder art of an empty project:
#   godot --headless --path . --import
#   godot --headless --path . -s godot_check.gd
extends SceneTree
func _init():
	var bad := 0
	var f = load("res://art/walk.tres")
	if not (f is SpriteFrames): print("NOT SPRITEFRAMES"); quit(1); return
	print("animations ", f.get_animation_names(), " frames ", f.get_frame_count("walk"), " fps ", f.get_animation_speed("walk"), " loop ", f.get_animation_loop("walk"))
	for i in f.get_frame_count("walk"):
		var t = f.get_frame_texture("walk", i)
		var one: Image = load("res://art/walk_0%d.png" % (i + 1)).get_image()
		var got: Image = t.get_image()
		one.convert(Image.FORMAT_RGBA8); got.convert(Image.FORMAT_RGBA8)
		var same = one.get_data() == got.get_data()
		print(i + 1, " ", t.get_class(), " ", t.region, " ", t.get_size(), " atlas ", t.atlas.resource_path, " same picture ", same)
		if not same or t.atlas.resource_path != "res://art/walk.png": bad += 1
	var s = AnimatedSprite2D.new()
	s.sprite_frames = f; s.play("walk"); print("plays ", s.is_playing(), " bad ", bad)
	s.free()
	quit(bad)
