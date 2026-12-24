import { expect, it } from "vitest";
import { timeText } from "./time-text.ts";

it("writes minutes and two digits of seconds, cutting off the part of a second", () => {
  expect([0, 9.99, 84, 222.4, 3600].map(timeText)).toEqual(["0:00", "0:09", "1:24", "3:42", "60:00"]);
});
