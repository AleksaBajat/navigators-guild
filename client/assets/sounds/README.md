# Sounds

The game looks in this folder and every folder inside it for `.ogg` files. Without them it runs silently.

`kenney/` holds the ones in use, from two free packs (CC0, no credit needed):
https://kenney.nl/assets/impact-sounds and https://kenney.nl/assets/rpg-audio. The packs have many more.

`mixed/` holds heavier hits, layered from those packs by `tools/mix_sounds.py`.

Which file plays when is set in `client/assets/sounds.json`. A name matches every file that starts with it, and the game
picks one at random, so repeated hits differ. Volume 1 is the file as it is. To use another sound, put its `.ogg` in this
folder and change the name. M turns sound on and off.
