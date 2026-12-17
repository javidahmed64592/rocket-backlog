import { createContext, useContext } from "react";

import type { User } from "@/lib/types";

/** Who is looking at the page. Only the owner sees the buttons for deleting and approving. */
export const UserContext = createContext<User>({ name: "", is_owner: false });

export const useUser = () => useContext(UserContext);
