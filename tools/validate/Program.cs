// Validates DOCX files with the Open XML SDK, Microsoft's own schema and semantic checks for
// the versions of Word in use: what it rejects, Word reports as a damaged file.
//
//   dotnet run --project tools/validate -- file.docx …

using DocumentFormat.OpenXml;
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Validation;

var validator = new OpenXmlValidator(FileFormatVersions.Microsoft365);
var failures = 0;

foreach (var path in args)
{
    try
    {
        using var document = WordprocessingDocument.Open(path, false);
        var errors = validator.Validate(document).ToList();
        foreach (var error in errors.Take(10))
        {
            Console.WriteLine($"{path}: {error.Part?.Uri} {error.Path?.XPath}: {error.Description}");
        }
        failures += errors.Count > 0 ? 1 : 0;
    }
    catch (Exception exception)
    {
        Console.WriteLine($"{path}: {exception.Message}");
        failures++;
    }
}

Console.WriteLine($"{args.Length} documents, {failures} invalid");
return failures == 0 && args.Length > 0 ? 0 : 1;
