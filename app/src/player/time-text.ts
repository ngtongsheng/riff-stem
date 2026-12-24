/** A position or a length as minutes and seconds, "1:24". */
export function timeText(seconds: number) {
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}
