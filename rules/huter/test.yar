// The harmless file that every antivirus program knows. It is written as bytes
// so that nothing takes this rule for the file itself.
rule EICAR_Test_File
{
    meta:
        author = "Hüter Home"
        description = "A harmless file for testing antivirus programs"
        reference = "https://www.eicar.org/download-anti-malware-testfile/"
    strings:
        $start = { 58 35 4F 21 50 25 40 41 50 5B 34 5C 50 5A 58 35 34 28 50 5E 29 37 43 43 29 37 7D 24 45 49 43 41 52 }
    condition:
        $start at 0 and filesize < 200
}
