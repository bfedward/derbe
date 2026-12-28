import { useQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { Link } from "react-router-dom";
import { currentUserQueryOptions, divisionsPageQueryOptions } from "@/api";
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

export function DivisionsPage() {
  const list = usePagedList();
  const query = useQuery(
    divisionsPageQueryOptions({ search: list.searchTerm, after: list.after }),
  );
  const { data: currentUser } = useQuery(currentUserQueryOptions());
  return (
    <>
      <PageHeading
        title="Division"
        action={
          currentUser?.role === "Admin" && (
            <Button asChild>
              <Link to={ROUTES.newDivision}>
                <Plus />
                Create Division
              </Link>
            </Button>
          )
        }
      />
      <ListSearch
        value={list.search}
        onChange={list.setSearch}
        label="Search divisions"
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
              {query.data.rows.map((division) => (
                <TableRow key={division.id}>
                  <TableCell className="font-medium">{division.name}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {query.data.rows.length === 0 && (
            <CardContent>
              <p className="text-sm text-muted-foreground">
                {list.search
                  ? "No divisions match your search."
                  : "No divisions configured."}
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
