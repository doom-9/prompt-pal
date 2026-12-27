import { Image, token } from "nsh";
import back from "./icons/back.svg";
import check from "./icons/check.svg";
import chevron from "./icons/chevron.svg";
import clear from "./icons/clear.svg";
import close from "./icons/close.svg";
import copy from "./icons/copy.svg";
import general from "./icons/general.svg";
import keyboard from "./icons/keyboard.svg";
import pin from "./icons/pin.svg";
import restart from "./icons/restart.svg";
import search from "./icons/search.svg";
import send from "./icons/send.svg";
import settings from "./icons/settings.svg";
import sparkle from "./icons/sparkle.svg";
import spinner from "./icons/spinner.svg";
import stop from "./icons/stop.svg";
import text from "./icons/text.svg";
import trash from "./icons/trash.svg";
import warning from "./icons/warning.svg";
import waveform from "./icons/waveform.svg";

const ICONS = {
  back,
  check,
  chevron,
  clear,
  close,
  copy,
  general,
  keyboard,
  pin,
  restart,
  search,
  send,
  settings,
  sparkle,
  spinner,
  stop,
  text,
  trash,
  warning,
  waveform,
};

export type IconName = keyof typeof ICONS;

export function Icon(props: { name: IconName; size: number; color?: string; class?: string }) {
  return (
    <Image
      src={ICONS[props.name]}
      class={props.class}
      style={{ width: props.size, height: props.size, tintColor: props.color ?? token("muted-foreground") }}
    />
  );
}
