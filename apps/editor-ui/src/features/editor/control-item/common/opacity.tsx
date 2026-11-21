import { FieldRow } from "@/components/ui/field-row";

const Opacity = ({
  value,
  onChange,
}: {
  value: number;
  onChange: (v: number) => void;
}) => (
  <FieldRow
    label="Opacity"
    value={value}
    min={0}
    max={100}
    step={1}
    unit="%"
    variant="compact"
    commitOnRelease
    labelWidth="w-12"
    numericWidth="w-[48px]"
    onChange={onChange}
  />
);

export default Opacity;
