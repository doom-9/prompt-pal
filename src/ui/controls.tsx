import { Text, View, type JSX } from "nsh";
import { Button, Tooltip } from "nsh/base";
import { Icon, type IconName } from "./Icon";
import { control } from "./surface";

/** A capsule of glass that holds the controls of one group. */
export function GlassGroup(props: { class?: string; tint?: string; children: JSX.Element }) {
  return (
    <View
      {...control}
      class={`h-9 flex-row items-center ${props.class ?? "px-1"}`}
      style={{ borderRadius: 18, glassEffect: "regular interactive", glassTintColor: props.tint, overflow: "hidden" }}
    >
      {props.children}
    </View>
  );
}

/** A button with an icon only: `label` is its tooltip and its name for
 * screen readers. */
export function IconButton(props: {
  name: IconName;
  label: string;
  onPress: () => void;
  testID?: string;
  color?: string;
  disabled?: boolean;
}) {
  return (
    <Button
      testID={props.testID}
      accessibilityLabel={props.label}
      disabled={props.disabled}
      onPress={props.onPress}
      tooltip={
        <Tooltip placement="bottom" class="rounded-md border border-border bg-popover px-2 py-1">
          <Text class="text-xs text-popover-foreground">{props.label}</Text>
        </Tooltip>
      }
      class="size-8 items-center justify-center rounded-full hover:bg-foreground/10 disabled:opacity-40"
    >
      <Icon name={props.name} size={16} color={props.color} />
    </Button>
  );
}

/** Something is being waited for. */
export function Spinner(props: { size: number; color?: string }) {
  return <Icon name="spinner" size={props.size} color={props.color} class="animate-spin" />;
}
