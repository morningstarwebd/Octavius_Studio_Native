import { FieldRow } from "@/components/ui/field-row";

const Rounded = ({
  value,
  onChange,
}: {
  value: number;
  onChange: (v: number) => void;
}) => (
  <FieldRow
    label="Round"
    ariaLabel="Corner radius"
    value={value}
    min={0}
    max={50}
    step={1}
    unit="px"
    variant="compact"
    commitOnRelease
    labelWidth="w-12"
    numericWidth="w-[48px]"
    onChange={onChange}
  />
);

export default Rounded;
