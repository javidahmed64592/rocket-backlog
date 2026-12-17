import { Link, Typography } from "@mui/material";
import { Link as RouterLink } from "react-router-dom";

import { shortUrl, splitText } from "@/lib/text";

/** Shows a text as it was written, with links for web addresses and issue numbers. */
export default function RichText({ text }: { text: string }) {
  return (
    <Typography
      component="div"
      sx={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}
    >
      {splitText(text).map((part, index) => {
        switch (part.kind) {
          case "url":
            return (
              <Link
                key={index}
                href={part.text}
                target="_blank"
                rel="noreferrer"
              >
                {shortUrl(part.text)}
              </Link>
            );
          case "issue":
            return (
              <Link
                key={index}
                component={RouterLink}
                to={`/issues/${part.id}`}
              >
                {part.text}
              </Link>
            );
          default:
            return part.text;
        }
      })}
    </Typography>
  );
}
