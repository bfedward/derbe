import { useQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { Link } from "react-router-dom";
import { currentUserQueryOptions, divisionsQueryOptions } from "@/api";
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
import { ROUTES } from "@/routes";

export function DivisionsPage() {
  const query = useQuery(divisionsQueryOptions());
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
              {query.data.map((division) => (
                <TableRow key={division.id}>
                  <TableCell className="font-medium">{division.name}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {query.data.length === 0 && (
            <CardContent>
              <p className="text-sm text-muted-foreground">No divisions configured.</p>
            </CardContent>
          )}
        </Card>
      )}
    </>
  );
}
