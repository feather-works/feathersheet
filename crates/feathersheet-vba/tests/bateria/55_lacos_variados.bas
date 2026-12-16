' Do Until IsEmpty, For com Step negativo e Exit For, While/Wend, Select Case True.
'@dados A1 = 5
'@dados A2 = 7
'@dados A3 = 9
'@espera B1 = 21
'@espera B2 = 10,7,4,
'@espera B3 = 3
'@espera B4 = médio
Sub Teste()
    Dim i As Long, s As Double, j As Long, k As String, n As Long, v As Double
    i = 1
    Do Until IsEmpty(Cells(i, 1))
        s = s + Cells(i, 1).Value
        i = i + 1
    Loop
    Range("B1").Value = s
    For j = 10 To 1 Step -3
        k = k & j & ","
        If j < 5 Then Exit For
    Next j
    Range("B2").Value = k
    While n < 3
        n = n + 1
    Wend
    Range("B3").Value = n
    v = 7
    Select Case True
        Case v > 10: Range("B4").Value = "alto"
        Case v > 5: Range("B4").Value = "médio"
        Case Else: Range("B4").Value = "baixo"
    End Select
End Sub
