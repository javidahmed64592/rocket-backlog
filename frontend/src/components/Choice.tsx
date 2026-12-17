import { MenuItem, TextField } from "@mui/material";

interface Props<T extends string> {
  label: string;
  value: T | "";
  options: readonly T[];
  onChange: (value: T) => void;
  /** Adds a first choice for no value, with this text. */
  empty?: string;
  disabled?: boolean;
  width?: number | string;
}

/** A small select for one of a few fixed words. */
export default function Choice<T extends string>({
  label,
  value,
  options,
  onChange,
  empty,
  disabled,
  width = 150,
}: Props<T>) {
  return (
    <TextField
      select
      size="small"
      label={label}
      value={value}
      disabled={disabled}
      onChange={(e) => onChange(e.target.value as T)}
      sx={{ width }}
      slotProps={{
        inputLabel: { shrink: true },
        select: { displayEmpty: true },
      }}
    >
      {empty !== undefined && <MenuItem value="">{empty}</MenuItem>}
      {options.map((option) => (
        <MenuItem key={option} value={option}>
          {option}
        </MenuItem>
      ))}
    </TextField>
  );
}
