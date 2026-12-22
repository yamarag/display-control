/** 押しっぱなしのキーの繰り返しは click になって、命令を何度も送ってしまう */
export function ignoreKeyRepeat(event: React.KeyboardEvent) {
  if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
}
