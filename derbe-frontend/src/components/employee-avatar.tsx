import { cn } from "cn";
import { type ProfilePictureSize, profilePictureUrl } from "@/api";
import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar";

type EmployeeAvatarProps = {
  firstName: string;
  lastName: string;
  pictureId: string | null;
  /** Which stored size to load: `small` (96 px) for lists, `large` (400 px) for profiles. */
  size?: ProfilePictureSize;
  /** `square` gives rounded corners, as in the sidebar. */
  shape?: "circle" | "square";
  className?: string;
  fallbackClassName?: string;
};

/** An employee's profile picture, or their initials when they have none or it fails to load. */
export function EmployeeAvatar({
  firstName,
  lastName,
  pictureId,
  size = "small",
  shape = "circle",
  className,
  fallbackClassName,
}: EmployeeAvatarProps) {
  const initials = `${firstName[0] ?? ""}${lastName[0] ?? ""}`;
  const square = shape === "square";

  return (
    <Avatar className={cn(square && "rounded-lg after:rounded-lg", className)}>
      {pictureId && (
        <AvatarImage
          src={profilePictureUrl(pictureId, size)}
          // The name is always shown next to the picture, so it needs no description.
          alt=""
          className={cn(square && "rounded-lg")}
        />
      )}
      <AvatarFallback className={cn(square && "rounded-lg", fallbackClassName)}>
        {initials}
      </AvatarFallback>
    </Avatar>
  );
}
