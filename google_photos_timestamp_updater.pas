program GooglePhotosTimestampUpdater;

{$mode objfpc}{$H+}

uses
  SysUtils, Classes, DateUtils, fpjson, jsonparser, Unix, BaseUnix, StrUtils;

type
  { Custom exception types for error handling }
  ECliError = class(Exception);
  EScanError = class(Exception);
  EMetadataError = class(Exception);
  EUpdateError = class(Exception);
  ELogError = class(Exception);

  { Data structures }
  TPhotoTakenTime = record
    Timestamp: String;
    Formatted: String;
  end;

  TPhotoMetadata = record
    Title: String;
    PhotoTakenTime: TPhotoTakenTime;
    CreationTime: TPhotoTakenTime;
    HasPhotoTakenTime: Boolean;
    HasCreationTime: Boolean;
  end;

  TScanResult = record
    MetadataFiles: TStringList;
    MediaFiles: TStringList;
    OrphanedMedia: TStringList;
  end;

  TProcessingResult = record
    TotalMetadataFiles: Integer;
    SuccessfulUpdates: Integer;
    FailedUpdates: Integer;
    MediaWithoutMetadata: Integer;
    Errors: TStringList;
  end;

  TDirectoryUpdateStats = record
    DirectoriesUpdated: Integer;
    DirectoriesSkipped: Integer;
    Errors: TStringList;
  end;

var
  LogFile: TextFile;
  LogFileName: String;
  ProcessingStats: TProcessingResult;

{ Logging functions }
procedure SetupLogging(const FolderPath: String);
var
  TimeStamp: String;
begin
  TimeStamp := FormatDateTime('yyyymmdd_hhnnss', Now);
  LogFileName := IncludeTrailingPathDelimiter(FolderPath) + 
                 'google_photos_updater_' + TimeStamp + '.log';
  
  try
    AssignFile(LogFile, LogFileName);
    Rewrite(LogFile);
    WriteLn('Log file created: ', LogFileName);
  except
    on E: Exception do
    begin
      WriteLn('Warning: Could not create log file: ', E.Message);
      WriteLn('Continuing with console logging only');
    end;
  end;
end;

procedure LogMessage(const Level, Message: String);
var
  TimeStamp: String;
  LogEntry: String;
begin
  TimeStamp := FormatDateTime('yyyy-mm-dd hh:nn:ss', Now);
  LogEntry := Format('%s [%s] %s', [TimeStamp, Level, Message]);
  
  WriteLn(LogEntry);
  
  try
    if TTextRec(LogFile).Mode = fmOutput then
    begin
      WriteLn(LogFile, LogEntry);
      Flush(LogFile);
    end;
  except
    // Ignore log file errors to prevent cascading failures
  end;
end;

procedure LogInfo(const Message: String);
begin
  LogMessage('INFO', Message);
end;

procedure LogWarning(const Message: String);
begin
  LogMessage('WARNING', Message);
end;

procedure LogError(const Message: String);
begin
  LogMessage('ERROR', Message);
end;

procedure LogSuccess(const Message: String);
begin
  LogMessage('SUCCESS', Message);
end;

procedure LogProgress(Current, Total: Integer; const ItemType: String);
var
  Percentage: Double;
begin
  if Total > 0 then
  begin
    Percentage := (Current / Total) * 100;
    LogInfo(Format('PROGRESS: %d/%d %s processed (%.1f%%)', 
                   [Current, Total, ItemType, Percentage]));
  end
  else
    LogInfo(Format('PROGRESS: %d %s processed', [Current, ItemType]));
end;

{ Command-line argument parsing and validation }
function ParseArgs: String;
begin
  if (ParamCount < 1) or (ParamStr(1) = '--help') or (ParamStr(1) = '-h') then
  begin
    WriteLn('Google Photos Timestamp Updater (Pascal)');
    WriteLn('Updates file timestamps based on Google Photos metadata');
    WriteLn('');
    WriteLn('Usage: ', ExtractFileName(ParamStr(0)), ' <folder_path>');
    WriteLn('');
    WriteLn('Arguments:');
    WriteLn('  folder_path    Path to the folder containing Google Photos export data');
    WriteLn('');
    WriteLn('Options:');
    WriteLn('  -h, --help     Show this help message');
    WriteLn('');
    WriteLn('This tool recursively processes all .supplemental-metadata.json files');
    WriteLn('in the specified folder and updates the corresponding media file timestamps');
    WriteLn('based on the photoTakenTime information.');
    
    if (ParamStr(1) = '--help') or (ParamStr(1) = '-h') then
      Halt(0)
    else
      raise ECliError.Create('Missing required argument: folder_path');
  end;
  
  Result := ParamStr(1);
end;

function ValidatePath(const Path: String): Boolean;
begin
  Result := False;
  
  if not DirectoryExists(Path) then
  begin
    if FileExists(Path) then
      raise ECliError.Create(Format('Path "%s" is not a directory', [Path]))
    else
      raise ECliError.Create(Format('Path "%s" does not exist', [Path]));
  end;
  
  // Test read access - simplified check
  if not DirectoryExists(Path) then
    LogWarning(Format('Directory "%s" may not be accessible', [Path]));
  
  Result := True;
end;

{ Directory scanning functions }
procedure ScanDirectoryRecursive(const RootPath: String; var ScanResult: TScanResult);
var
  SearchRec: TSearchRec;
  CurrentPath: String;
  FileName: String;
begin
  CurrentPath := IncludeTrailingPathDelimiter(RootPath);
  
  if FindFirst(CurrentPath + '*', faAnyFile, SearchRec) = 0 then
  begin
    repeat
      if (SearchRec.Name <> '.') and (SearchRec.Name <> '..') then
      begin
        FileName := CurrentPath + SearchRec.Name;
        
        if (SearchRec.Attr and faDirectory) <> 0 then
        begin
          // Recursively scan subdirectory
          ScanDirectoryRecursive(FileName, ScanResult);
        end
        else
        begin
          // Check if it's a metadata file
          if AnsiEndsStr('.supplemental-metadata.json', SearchRec.Name) then
          begin
            ScanResult.MetadataFiles.Add(FileName);
            LogInfo(Format('Found metadata file: %s', [FileName]));
          end
          else
          begin
            ScanResult.MediaFiles.Add(FileName);
          end;
        end;
      end;
    until FindNext(SearchRec) <> 0;
    FindClose(SearchRec);
  end;
end;

function ScanDirectory(const RootPath: String): TScanResult;
begin
  LogInfo(Format('Starting recursive directory scan of: %s', [RootPath]));
  
  Result.MetadataFiles := TStringList.Create;
  Result.MediaFiles := TStringList.Create;
  Result.OrphanedMedia := TStringList.Create;
  
  try
    ScanDirectoryRecursive(RootPath, Result);
    
    LogInfo(Format('Directory scan completed. Found %d metadata files and %d media files',
                   [Result.MetadataFiles.Count, Result.MediaFiles.Count]));
  except
    on E: Exception do
    begin
      LogError(Format('Error scanning directory "%s": %s', [RootPath, E.Message]));
      raise EScanError.Create(Format('Directory scan failed: %s', [E.Message]));
    end;
  end;
end;

{ Metadata parsing functions }
function ParseMetadataFile(const FilePath: String): TPhotoMetadata;
var
  JSONData: TJSONData;
  JSONObject: TJSONObject;
  PhotoTakenTimeObj: TJSONObject;
  CreationTimeObj: TJSONObject;
  FileContent: String;
  FileStream: TFileStream;
begin
  LogInfo(Format('Parsing metadata file: %s', [FilePath]));
  
  // Initialize result
  Result.Title := '';
  Result.PhotoTakenTime.Timestamp := '';
  Result.PhotoTakenTime.Formatted := '';
  Result.CreationTime.Timestamp := '';
  Result.CreationTime.Formatted := '';
  Result.HasPhotoTakenTime := False;
  Result.HasCreationTime := False;
  
  try
    // Read file content
    FileStream := TFileStream.Create(FilePath, fmOpenRead);
    try
      SetLength(FileContent, FileStream.Size);
      FileStream.ReadBuffer(FileContent[1], FileStream.Size);
    finally
      FileStream.Free;
    end;
    
    // Parse JSON
    JSONData := GetJSON(FileContent);
    try
      if not (JSONData is TJSONObject) then
        raise EMetadataError.Create('Invalid JSON format - root is not an object');
      
      JSONObject := TJSONObject(JSONData);
      
      // Extract title
      if JSONObject.Find('title') <> nil then
        Result.Title := JSONObject.Get('title', '');
      
      // Extract photoTakenTime
      if JSONObject.Find('photoTakenTime') <> nil then
      begin
        PhotoTakenTimeObj := JSONObject.Get('photoTakenTime', TJSONObject(nil));
        if PhotoTakenTimeObj <> nil then
        begin
          Result.PhotoTakenTime.Timestamp := PhotoTakenTimeObj.Get('timestamp', '');
          Result.PhotoTakenTime.Formatted := PhotoTakenTimeObj.Get('formatted', '');
          Result.HasPhotoTakenTime := Result.PhotoTakenTime.Timestamp <> '';
        end;
      end;
      
      // Extract creationTime (fallback)
      if JSONObject.Find('creationTime') <> nil then
      begin
        CreationTimeObj := JSONObject.Get('creationTime', TJSONObject(nil));
        if CreationTimeObj <> nil then
        begin
          Result.CreationTime.Timestamp := CreationTimeObj.Get('timestamp', '');
          Result.CreationTime.Formatted := CreationTimeObj.Get('formatted', '');
          Result.HasCreationTime := Result.CreationTime.Timestamp <> '';
        end;
      end;
      
      if not Result.HasPhotoTakenTime and not Result.HasCreationTime then
        raise EMetadataError.Create('No valid timestamp found in metadata');
      
      LogInfo(Format('Successfully parsed metadata: %s', [FilePath]));
      
    finally
      JSONData.Free;
    end;
    
  except
    on E: EJSONParser do
    begin
      LogError(Format('JSON parsing error in file "%s": %s', [FilePath, E.Message]));
      raise EMetadataError.Create(Format('Invalid JSON format: %s', [E.Message]));
    end;
    on E: Exception do
    begin
      LogError(Format('Error reading metadata file "%s": %s', [FilePath, E.Message]));
      raise EMetadataError.Create(Format('Failed to read metadata: %s', [E.Message]));
    end;
  end;
end;

function GetCorrespondingMediaFile(const MetadataPath: String): String;
const
  MetadataSuffix = '.supplemental-metadata.json';
begin
  if not AnsiEndsStr(MetadataSuffix, MetadataPath) then
    raise EMetadataError.Create(Format('Invalid metadata file path: %s', [MetadataPath]));
  
  Result := Copy(MetadataPath, 1, Length(MetadataPath) - Length(MetadataSuffix));
  LogInfo(Format('Resolved media file path: %s', [Result]));
end;

function VerifyMediaFileExists(const MediaFilePath: String): Boolean;
begin
  Result := FileExists(MediaFilePath);
  if not Result then
    LogWarning(Format('Media file does not exist: %s', [MediaFilePath]))
  else
    LogInfo(Format('Media file verified: %s', [MediaFilePath]));
end;

{ Timestamp conversion and update functions }
function ConvertTimestampForFileOperations(const TimestampStr: String): Int64;
var
  Timestamp: Int64;
  CurrentTime: Int64;
  MinTimestamp: Int64; // January 1, 1990
  MaxTimestamp: Int64; // 1 year from now
begin
  try
    Timestamp := StrToInt64(TimestampStr);
  except
    on E: Exception do
      raise EUpdateError.Create(Format('Invalid timestamp format: %s', [TimestampStr]));
  end;
  
  if Timestamp <= 0 then
    raise EUpdateError.Create(Format('Invalid timestamp: %d (must be positive)', [Timestamp]));
  
  CurrentTime := DateTimeToUnix(Now);
  MinTimestamp := DateTimeToUnix(EncodeDate(1990, 1, 1));
  MaxTimestamp := CurrentTime + (365 * 24 * 60 * 60); // 1 year from now
  
  if Timestamp < MinTimestamp then
    raise EUpdateError.Create(Format('Timestamp %d appears to be too old (before 1990)', [Timestamp]));
  
  if Timestamp > MaxTimestamp then
    raise EUpdateError.Create(Format('Timestamp %d appears to be too far in the future', [Timestamp]));
  
  Result := Timestamp;
  LogInfo(Format('Timestamp %d validated successfully', [Timestamp]));
end;

function UpdateFileTimestamps(const FilePath: String; Timestamp: Int64): Boolean;
var
  ValidatedTimestamp: Int64;
  ReadableTime: String;
  UTimbuf: TUTimBuf;
begin
  Result := False;
  LogInfo(Format('Updating timestamps for file: %s with timestamp: %d', [FilePath, Timestamp]));
  
  try
    ValidatedTimestamp := ConvertTimestampForFileOperations(IntToStr(Timestamp));
    
    // Convert timestamp to readable format for logging
    ReadableTime := FormatDateTime('yyyy-mm-dd hh:nn:ss', UnixToDateTime(ValidatedTimestamp));
    
    // Update file timestamps using Unix system call
    UTimbuf.actime := ValidatedTimestamp;  // Access time
    UTimbuf.modtime := ValidatedTimestamp; // Modification time
    
    if FpUTime(PChar(FilePath), @UTimbuf) = 0 then
    begin
      LogSuccess(Format('Updated timestamps for "%s" to %s', [FilePath, ReadableTime]));
      Result := True;
    end
    else
    begin
      LogError(Format('Failed to update timestamps for file: %s (errno: %d)', [FilePath, fpGetErrno]));
    end;
    
  except
    on E: Exception do
    begin
      LogError(Format('Error updating timestamps for file "%s": %s', [FilePath, E.Message]));
    end;
  end;
end;

{ Orphaned media detection }
procedure DetectOrphanedMediaFiles(var ScanResult: TScanResult);
var
  I: Integer;
  MediaFile: String;
  ExpectedMetadataFile: String;
  Found: Boolean;
  J: Integer;
begin
  LogInfo('Starting orphaned media file detection');
  
  for I := 0 to ScanResult.MediaFiles.Count - 1 do
  begin
    MediaFile := ScanResult.MediaFiles[I];
    ExpectedMetadataFile := MediaFile + '.supplemental-metadata.json';
    Found := False;
    
    // Check if corresponding metadata file exists
    for J := 0 to ScanResult.MetadataFiles.Count - 1 do
    begin
      if ScanResult.MetadataFiles[J] = ExpectedMetadataFile then
      begin
        Found := True;
        Break;
      end;
    end;
    
    if not Found then
    begin
      ScanResult.OrphanedMedia.Add(MediaFile);
      LogWarning(Format('Media file without metadata: %s', [MediaFile]));
    end;
  end;
  
  if ScanResult.OrphanedMedia.Count > 0 then
    LogInfo(Format('Found %d media files without corresponding metadata', [ScanResult.OrphanedMedia.Count]))
  else
    LogInfo('No orphaned media files found - all media files have corresponding metadata');
end;

{ Single file processing }
function ProcessSingleMetadataFile(const MetadataFilePath: String): Boolean;
var
  Metadata: TPhotoMetadata;
  MediaFilePath: String;
  TimestampStr: String;
  Timestamp: Int64;
begin
  Result := False;
  LogInfo(Format('Processing metadata file: %s', [MetadataFilePath]));
  
  try
    // Parse metadata file
    Metadata := ParseMetadataFile(MetadataFilePath);
    
    // Determine which timestamp to use
    if Metadata.HasPhotoTakenTime then
      TimestampStr := Metadata.PhotoTakenTime.Timestamp
    else if Metadata.HasCreationTime then
    begin
      TimestampStr := Metadata.CreationTime.Timestamp;
      LogInfo('Using creationTime as fallback for photoTakenTime');
    end
    else
      raise EMetadataError.Create('No valid timestamp found');
    
    // Convert timestamp
    Timestamp := StrToInt64(TimestampStr);
    
    // Get corresponding media file path
    MediaFilePath := GetCorrespondingMediaFile(MetadataFilePath);
    
    // Verify media file exists
    if not VerifyMediaFileExists(MediaFilePath) then
    begin
      LogWarning(Format('Media file not found: %s', [MediaFilePath]));
      Inc(ProcessingStats.FailedUpdates);
      ProcessingStats.Errors.Add(Format('Media file not found: %s', [MediaFilePath]));
      Exit;
    end;
    
    // Update file timestamps
    if UpdateFileTimestamps(MediaFilePath, Timestamp) then
    begin
      Inc(ProcessingStats.SuccessfulUpdates);
      Result := True;
      LogInfo(Format('Successfully processed: %s -> %s', [MetadataFilePath, MediaFilePath]));
    end
    else
    begin
      Inc(ProcessingStats.FailedUpdates);
      ProcessingStats.Errors.Add(Format('Failed to update timestamps: %s', [MediaFilePath]));
    end;
    
  except
    on E: Exception do
    begin
      Inc(ProcessingStats.FailedUpdates);
      ProcessingStats.Errors.Add(Format('Error processing %s: %s', [MetadataFilePath, E.Message]));
      LogError(Format('Error processing metadata file "%s": %s', [MetadataFilePath, E.Message]));
    end;
  end;
end;

{ Main processing orchestration }
procedure ProcessAllMetadataFiles(const MetadataFiles: TStringList);
var
  I: Integer;
  MetadataFile: String;
begin
  LogInfo('Starting main processing orchestration');
  LogInfo(Format('Processing %d metadata files', [MetadataFiles.Count]));
  
  for I := 0 to MetadataFiles.Count - 1 do
  begin
    MetadataFile := MetadataFiles[I];
    
    // Process single metadata file
    ProcessSingleMetadataFile(MetadataFile);
    
    // Report progress at regular intervals
    if ((I + 1) mod 10 = 0) or (I + 1 = MetadataFiles.Count) or (MetadataFiles.Count <= 20) then
    begin
      LogProgress(I + 1, MetadataFiles.Count, 'metadata files');
      LogInfo(Format('Current status: %d successful, %d failed', 
                     [ProcessingStats.SuccessfulUpdates, ProcessingStats.FailedUpdates]));
    end;
  end;
  
  LogInfo('Main processing orchestration completed');
  LogInfo(Format('Final results: %d successful, %d failed updates', 
                 [ProcessingStats.SuccessfulUpdates, ProcessingStats.FailedUpdates]));
end;

{ Processing summary }
procedure LogProcessingSummary;
var
  I: Integer;
  SuccessRate: Double;
begin
  LogInfo('=' + StringOfChar('=', 59));
  LogInfo('PROCESSING SUMMARY');
  LogInfo('=' + StringOfChar('=', 59));
  LogInfo(Format('Total metadata files found: %d', [ProcessingStats.TotalMetadataFiles]));
  LogInfo(Format('Successful timestamp updates: %d', [ProcessingStats.SuccessfulUpdates]));
  LogInfo(Format('Failed timestamp updates: %d', [ProcessingStats.FailedUpdates]));
  LogInfo(Format('Media files without metadata: %d', [ProcessingStats.MediaWithoutMetadata]));
  
  if ProcessingStats.Errors.Count > 0 then
  begin
    LogInfo(Format('Total errors encountered: %d', [ProcessingStats.Errors.Count]));
    LogInfo('Error details:');
    for I := 0 to ProcessingStats.Errors.Count - 1 do
      LogInfo(Format('  - %s', [ProcessingStats.Errors[I]]));
  end
  else
    LogInfo('No errors encountered during processing');
  
  if ProcessingStats.TotalMetadataFiles > 0 then
  begin
    SuccessRate := (ProcessingStats.SuccessfulUpdates / ProcessingStats.TotalMetadataFiles) * 100;
    LogInfo(Format('Success rate: %.1f%%', [SuccessRate]));
  end;
  
  LogInfo('=' + StringOfChar('=', 59));
end;

{ Main program }
procedure RunProcessing(const FolderPath: String);
var
  ScanResult: TScanResult;
begin
  LogInfo('=== Google Photos Timestamp Updater (Pascal) ===');
  LogInfo(Format('Processing folder: %s', [FolderPath]));
  
  try
    // Step 1: Scan directory for metadata and media files
    LogInfo('Step 1: Scanning directory structure');
    ScanResult := ScanDirectory(FolderPath);
    
    if ScanResult.MetadataFiles.Count = 0 then
    begin
      LogWarning('No metadata files found in the specified directory');
      WriteLn('No .supplemental-metadata.json files found in the specified directory.');
      WriteLn('Please ensure you''re pointing to a Google Photos export folder.');
      Exit;
    end;
    
    // Step 2: Detect orphaned media files
    LogInfo('Step 2: Detecting orphaned media files');
    DetectOrphanedMediaFiles(ScanResult);
    
    // Initialize processing statistics
    ProcessingStats.TotalMetadataFiles := ScanResult.MetadataFiles.Count;
    ProcessingStats.SuccessfulUpdates := 0;
    ProcessingStats.FailedUpdates := 0;
    ProcessingStats.MediaWithoutMetadata := ScanResult.OrphanedMedia.Count;
    ProcessingStats.Errors := TStringList.Create;
    
    // Step 3: Process all metadata files
    LogInfo('Step 3: Processing metadata files and updating timestamps');
    ProcessAllMetadataFiles(ScanResult.MetadataFiles);
    
    // Step 4: Display final summary
    LogInfo('Step 4: Generating final summary');
    LogProcessingSummary;
    
    // Display summary to console
    WriteLn;
    WriteLn('=' + StringOfChar('=', 60));
    WriteLn('PROCESSING COMPLETE');
    WriteLn('=' + StringOfChar('=', 60));
    WriteLn(Format('Total metadata files processed: %d', [ProcessingStats.TotalMetadataFiles]));
    WriteLn(Format('Successful timestamp updates: %d', [ProcessingStats.SuccessfulUpdates]));
    WriteLn(Format('Failed timestamp updates: %d', [ProcessingStats.FailedUpdates]));
    WriteLn(Format('Media files without metadata: %d', [ProcessingStats.MediaWithoutMetadata]));
    
    if ProcessingStats.TotalMetadataFiles > 0 then
    begin
      WriteLn(Format('Success rate: %.1f%%', 
                     [(ProcessingStats.SuccessfulUpdates / ProcessingStats.TotalMetadataFiles) * 100]));
    end;
    
    WriteLn;
    WriteLn(Format('Detailed log file created: %s', [LogFileName]));
    
    if ProcessingStats.Errors.Count > 0 then
    begin
      WriteLn(Format('%d errors encountered during processing.', [ProcessingStats.Errors.Count]));
      WriteLn('Check the log file for detailed error information.');
    end;
    
    WriteLn('=' + StringOfChar('=', 60));
    
  finally
    // Clean up
    if Assigned(ScanResult.MetadataFiles) then ScanResult.MetadataFiles.Free;
    if Assigned(ScanResult.MediaFiles) then ScanResult.MediaFiles.Free;
    if Assigned(ScanResult.OrphanedMedia) then ScanResult.OrphanedMedia.Free;
    if Assigned(ProcessingStats.Errors) then ProcessingStats.Errors.Free;
  end;
end;

{ Main program entry point }
var
  FolderPath: String;
begin
  try
    WriteLn('Google Photos Timestamp Updater (Pascal)');
    
    // Parse and validate command-line arguments
    FolderPath := ParseArgs;
    WriteLn(Format('Processing folder: %s', [FolderPath]));
    
    if not ValidatePath(FolderPath) then
      Exit;
    
    WriteLn('Path validation successful - folder is accessible.');
    
    // Initialize logging
    SetupLogging(FolderPath);
    
    // Run main processing
    RunProcessing(FolderPath);
    
    LogInfo('Processing completed successfully');
    
  except
    on E: ECliError do
    begin
      WriteLn('Error: ', E.Message);
      ExitCode := 2;
    end;
    on E: EScanError do
    begin
      WriteLn('Scan Error: ', E.Message);
      LogError(Format('Scan error: %s', [E.Message]));
      ExitCode := 3;
    end;
    on E: EMetadataError do
    begin
      WriteLn('Metadata Error: ', E.Message);
      LogError(Format('Metadata error: %s', [E.Message]));
      ExitCode := 4;
    end;
    on E: EUpdateError do
    begin
      WriteLn('Update Error: ', E.Message);
      LogError(Format('Update error: %s', [E.Message]));
      ExitCode := 5;
    end;
    on E: Exception do
    begin
      WriteLn('Unexpected Error: ', E.Message);
      LogError(Format('Unexpected error: %s', [E.Message]));
      ExitCode := 1;
    end;
  end;
  
  // Close log file
  try
    if TTextRec(LogFile).Mode = fmOutput then
      CloseFile(LogFile);
  except
    // Ignore errors when closing log file
  end;
end.