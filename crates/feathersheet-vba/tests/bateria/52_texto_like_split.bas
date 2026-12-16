' Like, Split, Join, InStr, InStrRev, StrReverse, String, Replace, Mid$, StrComp e Val.
'@espera A1 = TRUE
'@espera A2 = TRUE
'@espera A3 = b
'@espera A4 = x-y
'@espera A5 = 3
'@espera A6 = 5
'@espera A7 = cba
'@espera A8 = zzz
'@espera A9 = a+b+c
'@espera A10 = anil
'@espera A11 = 1
'@espera A12 = 2
'@espera A13 = -1
'@espera A14 = 12
'@espera A15 = FALSE
Sub Teste()
    Range("A1").Value = "Abacaxi" Like "A*"
    Range("A2").Value = "abc" Like "[a-c]b?"
    Range("A3").Value = Split("a;b;c", ";")(1)
    Range("A4").Value = Join(Array("x", "y"), "-")
    Range("A5").Value = InStr(1, "banana", "na")
    Range("A6").Value = InStrRev("banana", "na")
    Range("A7").Value = StrReverse("abc")
    Range("A8").Value = String(3, "z")
    Range("A9").Value = Replace("a-b-c", "-", "+")
    Range("A10").Value = Mid$("planilha", 3, 4)
    Range("A11").Value = Len(Trim("  x  "))
    Range("A12").Value = UBound(Split("1,2,3", ","))
    Range("A13").Value = StrComp("a", "B", vbTextCompare)
    Range("A14").Value = Val("12abc")
    Range("A15").Value = "abc" Like "A*"
End Sub
