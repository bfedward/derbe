import { useQuery } from "@tanstack/react-query";
import { myProfileQueryOptions } from "@/api";
import { Detail } from "@/components/detail";
import { PageHeading } from "@/components/page-heading";
import { QueryMessage } from "@/components/query-message";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Card, CardContent } from "@/components/ui/card";
import { ROLE_LABELS } from "@/features/employees/constants";

export function MyProfilePage() {
  const query = useQuery(myProfileQueryOptions());
  if (query.isPending || query.isError) return <QueryMessage error={query.error} />;

  const profile = query.data;
  const fullName = `${profile.first_name} ${profile.last_name}`;
  const initials = `${profile.first_name[0] ?? ""}${profile.last_name[0] ?? ""}`;

  return (
    <>
      <PageHeading title="My Profile" />
      <Card>
        <CardContent className="grid max-w-2xl gap-6 pt-6">
          {/* The profile picture upload will go here. */}
          <div className="flex items-center gap-4">
            <Avatar className="size-16 rounded-lg">
              <AvatarFallback className="rounded-lg text-lg">{initials}</AvatarFallback>
            </Avatar>
            <div className="grid gap-0.5">
              <span className="text-lg font-medium">{fullName}</span>
              <span className="text-sm text-muted-foreground">{profile.job_title}</span>
            </div>
          </div>

          <dl className="grid gap-5 sm:grid-cols-2">
            <Detail label="First name">{profile.first_name}</Detail>
            <Detail label="Last name">{profile.last_name}</Detail>
            <Detail label="Email">{profile.email}</Detail>
            <Detail label="Job title">{profile.job_title}</Detail>
            <Detail label="Manager">
              {profile.manager ?? (
                <span className="text-muted-foreground">No manager</span>
              )}
            </Detail>
            <Detail label="Role">{ROLE_LABELS[profile.role]}</Detail>
            <Detail label="Division">{profile.division}</Detail>
            <Detail label="Employment type">{profile.employment_type}</Detail>
            <Detail label="Location">{profile.location}</Detail>
          </dl>
        </CardContent>
      </Card>
    </>
  );
}
