import { useQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { Link } from "react-router-dom";
import { currentUserQueryOptions, leaveTypesPageQueryOptions } from "@/api";
import { ListSearch, PageControls } from "@/components/list-controls";
import { PageHeading } from "@/components/page-heading";
import { QueryMessage } from "@/components/query-message";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { usePagedList } from "@/hooks/use-paged-list";
import { ROUTES } from "@/routes";

export function LeaveTypesPage() {
  const list = usePagedList();
  const query = useQuery(
    leaveTypesPageQueryOptions({ search: list.searchTerm, after: list.after }),
  );
  const { data: currentUser } = useQuery(currentUserQueryOptions());
  return (
    <>
      <PageHeading
        title="Leave Types"
        action={
          currentUser?.role === "Admin" && (
            <Button asChild>
              <Link to={ROUTES.newLeaveType}>
                <Plus />
                Create Leave Type
              </Link>
            </Button>
          )
        }
      />
      <ListSearch
        value={list.search}
        onChange={list.setSearch}
        label="Search leave types"
      />
      {query.isPending || query.isError ? (
        <QueryMessage error={query.error} />
      ) : (
        <Card>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Name</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {query.data.rows.map((leaveType) => (
                <TableRow key={leaveType.id}>
                  <TableCell className="font-medium">{leaveType.name}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {query.data.rows.length === 0 && (
            <CardContent>
              <p className="text-sm text-muted-foreground">
                {list.search
                  ? "No leave types match your search."
                  : "No leave types configured."}
              </p>
            </CardContent>
          )}
          <PageControls
            pageNumber={list.pageNumber}
            hasPrevious={list.hasPrevious}
            nextCursor={query.data.next_cursor}
            isLoading={query.isPlaceholderData}
            onPrevious={list.previous}
            onNext={list.next}
          />
        </Card>
      )}
    </>
  );
}
