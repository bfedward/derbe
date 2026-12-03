import { useQuery } from "@tanstack/react-query";
import { myProfileQueryOptions } from "@/api";
import { Detail } from "@/components/detail";
import { PageHeading } from "@/components/page-heading";
import { QueryMessage } from "@/components/query-message";
import { Card, CardContent } from "@/components/ui/card";
import { ROLE_LABELS } from "@/features/employees/constants";
import { ProfilePictureEditor } from "../components/profile-picture-editor";

export function MyProfilePage() {
  const query = useQuery(myProfileQueryOptions());
  if (query.isPending || query.isError) return <QueryMessage error={query.error} />;

  const profile = query.data;
  const fullName = `${profile.first_name} ${profile.last_name}`;

  return (
    <>
      <PageHeading title="My Profile" />
      <Card>
        <CardContent className="grid max-w-2xl gap-6 pt-6">
          <ProfilePictureEditor
            employeeUnid={profile.employee_unid}
            firstName={profile.first_name}
            lastName={profile.last_name}
            pictureId={profile.profile_picture_id}
          >
            <div className="grid gap-0.5">
              <span className="text-lg font-medium">{fullName}</span>
              <span className="text-sm text-muted-foreground">{profile.job_title}</span>
            </div>
          </ProfilePictureEditor>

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
