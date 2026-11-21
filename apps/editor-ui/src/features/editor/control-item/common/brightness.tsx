import { FieldRow } from "@/components/ui/field-row";

const Brightness = ({
  value,
  onChange,
}: {
  value: number;
  onChange: (v: number) => void;
}) => (
  <FieldRow
    label="Brightness"
    value={value}
    min={0}
    max={100}
    step={1}
    unit="%"
    variant="spread"
    commitOnRelease
    onChange={onChange}
  />
);

export default Brightness;
